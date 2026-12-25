//! Pure-AST Draft-07 JSON Schema generator built directly from `syn` struct/enum definitions.
//!
//! Supports generics substitution (e.g. `PanEnvelope<T>`), `#[serde(flatten)]`,
//! `#[serde(transparent)]`, `#[serde(untagged)]`, `#[serde(rename / rename_all)]`,
//! `Option<T>`, `Vec<T>`, `BTreeMap<K, V>`, unit enums, and recursive `$ref` `definitions`.

use crate::docparse::parse_doc_comment;
use crate::scanner::ast_util::{
    apply_serde_rename_all, extract_doc_string, parse_serde_attrs, to_snake_case,
    type_to_clean_string, unwrap_map_type, unwrap_option_type, unwrap_vec_type,
};
use crate::scanner::constants::{
    DiscoveredConstants, extract_enum_as_str_map, resolve_variant_wire_value,
};
use crate::scanner::index::CrateIndex;
use crate::spec::TypeSchemaSpec;
use serde_json::{Map, Value, json};
use std::collections::{BTreeMap, HashMap, HashSet};
use syn::{Fields, GenericArgument, GenericParam, PathArguments, Type};

/// Build a Draft-07 JSON Schema `Value` for any Rust `Type` defined inside `index`.
pub fn build_type_schema(
    ty: &Type,
    index: &CrateIndex,
    consts: &DiscoveredConstants,
) -> Option<Value> {
    let mut defs: BTreeMap<String, Value> = BTreeMap::new();
    let mut visiting: HashSet<String> = HashSet::new();
    let empty_subst = HashMap::new();

    let mut root = resolve_root_type(ty, index, consts, &empty_subst, &mut defs, &mut visiting)?;
    if let Value::Object(ref mut map) = root {
        map.insert(
            "$schema".into(),
            Value::String("http://json-schema.org/draft-07/schema#".into()),
        );
        if !defs.is_empty() {
            let mut defs_obj = Map::new();
            for (k, v) in defs {
                defs_obj.insert(k, v);
            }
            map.insert("definitions".into(), Value::Object(defs_obj));
        }
    }
    Some(root)
}

/// Build a standalone [`TypeSchemaSpec`] for a named struct or enum (for reusable request schemas).
pub fn build_named_schema_spec(
    name: &str,
    index: &CrateIndex,
    consts: &DiscoveredConstants,
) -> Option<TypeSchemaSpec> {
    let ty: Type = syn::parse_str(name).ok()?;
    let schema = build_type_schema(&ty, index, consts)?;

    let (module_path, doc_raw) = if let Some(st) = index.structs.get(name) {
        (st.module_path.clone(), extract_doc_string(&st.item.attrs))
    } else {
        let en = index.enums.get(name)?;
        (en.module_path.clone(), extract_doc_string(&en.item.attrs))
    };

    let parsed = parse_doc_comment(&doc_raw);
    let description = match parsed.remarks {
        Some(remarks) => format!("{} {remarks}", parsed.summary),
        None => parsed.summary,
    };

    Some(TypeSchemaSpec {
        id: to_snake_case(name),
        name: name.to_owned(),
        rust_path: format!("{module_path}::{name}"),
        description,
        schema,
    })
}

/// Extract top-level property names from a generated JSON Schema object.
pub fn extract_schema_properties(schema: Option<&Value>) -> Vec<String> {
    schema
        .and_then(|val| val.get("properties"))
        .and_then(Value::as_object)
        .map(|props| props.keys().cloned().collect())
        .unwrap_or_default()
}

fn resolve_root_type(
    ty: &Type,
    index: &CrateIndex,
    consts: &DiscoveredConstants,
    subst: &HashMap<String, Type>,
    defs: &mut BTreeMap<String, Value>,
    visiting: &mut HashSet<String>,
) -> Option<Value> {
    if let Type::Path(tp) = ty
        && let Some(seg) = tp.path.segments.last()
    {
        let name = seg.ident.to_string();
        if let Some(sub_ty) = subst.get(&name) {
            return resolve_root_type(sub_ty, index, consts, subst, defs, visiting);
        }
        let type_args = extract_type_args(&seg.arguments);
        if let Some(st) = index.structs.get(&name) {
            return Some(build_struct_schema(
                &st.item, &type_args, index, consts, subst, defs, visiting,
            ));
        }
        if let Some(en) = index.enums.get(&name) {
            return Some(build_enum_schema(
                &en.item, index, consts, subst, defs, visiting,
            ));
        }
    }
    Some(build_field_type_schema(
        ty, index, consts, subst, defs, visiting,
    ))
}

fn build_field_type_schema(
    ty: &Type,
    index: &CrateIndex,
    consts: &DiscoveredConstants,
    subst: &HashMap<String, Type>,
    defs: &mut BTreeMap<String, Value>,
    visiting: &mut HashSet<String>,
) -> Value {
    // Handle `Option<T>`
    if let Some(inner) = unwrap_option_type(ty) {
        let inner_schema = build_field_type_schema(inner, index, consts, subst, defs, visiting);
        return make_nullable(inner_schema);
    }

    // Handle `Vec<T>`
    if let Some(inner) = unwrap_vec_type(ty) {
        let item_schema = build_field_type_schema(inner, index, consts, subst, defs, visiting);
        return json!({
            "type": "array",
            "items": item_schema,
        });
    }

    // Handle `BTreeMap<K, V>` / `HashMap<K, V>`
    if let Some((_, val_ty)) = unwrap_map_type(ty) {
        let val_schema = build_field_type_schema(val_ty, index, consts, subst, defs, visiting);
        return json!({
            "type": "object",
            "additionalProperties": val_schema,
        });
    }

    if let Type::Path(tp) = ty
        && let Some(seg) = tp.path.segments.last()
    {
        let name = seg.ident.to_string();
        if let Some(sub_ty) = subst.get(&name) {
            return build_field_type_schema(sub_ty, index, consts, subst, defs, visiting);
        }

        // Primitive & standard library types
        match name.as_str() {
            "String" | "str" | "Cow" => return json!({ "type": "string" }),
            "bool" => return json!({ "type": "boolean" }),
            "u8" => return json!({ "type": "integer", "format": "uint8", "minimum": 0 }),
            "u16" => return json!({ "type": "integer", "format": "uint16", "minimum": 0 }),
            "u32" => return json!({ "type": "integer", "format": "uint32", "minimum": 0 }),
            "u64" | "usize" => {
                return json!({ "type": "integer", "format": "uint64", "minimum": 0 });
            }
            "i8" => return json!({ "type": "integer", "format": "int8" }),
            "i16" => return json!({ "type": "integer", "format": "int16" }),
            "i32" => return json!({ "type": "integer", "format": "int32" }),
            "i64" | "isize" => return json!({ "type": "integer", "format": "int64" }),
            "f32" | "f64" => return json!({ "type": "number" }),
            "Value" => return json!(true),
            _ => {}
        }

        let type_args = extract_type_args(&seg.arguments);

        // Transparent newtype structs unwrap directly to their inner type (like `schemars`)
        if let Some(st) = index.structs.get(&name) {
            let serde_attrs = parse_serde_attrs(&st.item.attrs);
            if serde_attrs.transparent
                && let Fields::Unnamed(ref unnamed) = st.item.fields
                && let Some(first) = unnamed.unnamed.first()
            {
                return build_field_type_schema(&first.ty, index, consts, subst, defs, visiting);
            }

            let def_key = if type_args.is_empty() {
                name.clone()
            } else {
                let args_suffix: Vec<String> = type_args.iter().map(type_to_clean_string).collect();
                format!("{name}_for_{}", args_suffix.join("_"))
            };

            if !defs.contains_key(&def_key) && visiting.insert(def_key.clone()) {
                let sub_schema =
                    build_struct_schema(&st.item, &type_args, index, consts, subst, defs, visiting);
                defs.insert(def_key.clone(), sub_schema);
                visiting.remove(&def_key);
            }
            return json!({ "$ref": format!("#/definitions/{def_key}") });
        }

        if let Some(en) = index.enums.get(&name) {
            if !defs.contains_key(&name) && visiting.insert(name.clone()) {
                let sub_schema = build_enum_schema(&en.item, index, consts, subst, defs, visiting);
                defs.insert(name.clone(), sub_schema);
                visiting.remove(&name);
            }
            return json!({ "$ref": format!("#/definitions/{name}") });
        }
    }

    if let Type::Reference(r) = ty {
        return build_field_type_schema(&r.elem, index, consts, subst, defs, visiting);
    }

    json!({ "type": "string" })
}

fn build_struct_schema(
    item: &syn::ItemStruct,
    type_args: &[Type],
    index: &CrateIndex,
    consts: &DiscoveredConstants,
    parent_subst: &HashMap<String, Type>,
    defs: &mut BTreeMap<String, Value>,
    visiting: &mut HashSet<String>,
) -> Value {
    let serde_container = parse_serde_attrs(&item.attrs);
    let doc_raw = extract_doc_string(&item.attrs);
    let parsed_doc = parse_doc_comment(&doc_raw);

    // Build generic substitution table (e.g. `T -> MyPayload`)
    let mut local_subst = parent_subst.clone();
    let generic_names: Vec<String> = item
        .generics
        .params
        .iter()
        .filter_map(|p| match p {
            GenericParam::Type(tp) => Some(tp.ident.to_string()),
            _ => None,
        })
        .collect();
    for (param_name, arg_ty) in generic_names.iter().zip(type_args.iter()) {
        local_subst.insert(param_name.clone(), arg_ty.clone());
    }

    // Transparent newtype struct
    if serde_container.transparent
        && let Fields::Unnamed(ref unnamed) = item.fields
        && let Some(first) = unnamed.unnamed.first()
    {
        let mut s = build_field_type_schema(&first.ty, index, consts, &local_subst, defs, visiting);
        if let Value::Object(ref mut obj) = s {
            obj.insert("title".into(), Value::String(item.ident.to_string()));
            if !parsed_doc.summary.is_empty() {
                obj.insert("description".into(), Value::String(parsed_doc.summary));
            }
        }
        return s;
    }

    let mut props = Map::new();
    let mut required = Vec::new();
    let mut additional_props: Option<Value> = None;

    if let Fields::Named(ref named) = item.fields {
        for field in &named.named {
            let serde_f = parse_serde_attrs(&field.attrs);
            if serde_f.skip || serde_f.skip_serializing {
                continue;
            }
            if serde_f.flatten {
                apply_flattened_field(
                    &field.ty,
                    index,
                    consts,
                    &local_subst,
                    defs,
                    visiting,
                    &mut props,
                    &mut required,
                    &mut additional_props,
                );
                continue;
            }

            let raw_name = field.ident.as_ref().expect("named field").to_string();
            let wire_name = if let Some(r) = serde_f.rename {
                r
            } else if let Some(ref rule) = serde_container.rename_all {
                apply_serde_rename_all(&raw_name, rule)
            } else {
                raw_name
            };

            let mut f_schema =
                build_field_type_schema(&field.ty, index, consts, &local_subst, defs, visiting);
            let f_doc = parse_doc_comment(&extract_doc_string(&field.attrs));
            if !f_doc.summary.is_empty() {
                f_schema = attach_description(f_schema, &f_doc.summary);
            }

            if !serde_f.default && unwrap_option_type(&field.ty).is_none() {
                required.push(Value::String(wire_name.clone()));
            }
            props.insert(wire_name, f_schema);
        }
    }

    let title = if type_args.is_empty() {
        item.ident.to_string()
    } else {
        let args_str: Vec<String> = type_args.iter().map(type_to_clean_string).collect();
        format!("{}_for_{}", item.ident, args_str.join("_"))
    };

    let mut obj = Map::new();
    obj.insert("title".into(), Value::String(title));
    if !parsed_doc.summary.is_empty() {
        obj.insert("description".into(), Value::String(parsed_doc.summary));
    }
    obj.insert("type".into(), Value::String("object".into()));
    if !props.is_empty() {
        obj.insert("properties".into(), Value::Object(props));
    }
    if !required.is_empty() {
        obj.insert("required".into(), Value::Array(required));
    }
    if let Some(ap) = additional_props {
        obj.insert("additionalProperties".into(), ap);
    }
    Value::Object(obj)
}

#[allow(clippy::too_many_arguments)]
fn apply_flattened_field(
    ty: &Type,
    index: &CrateIndex,
    consts: &DiscoveredConstants,
    subst: &HashMap<String, Type>,
    defs: &mut BTreeMap<String, Value>,
    visiting: &mut HashSet<String>,
    props: &mut Map<String, Value>,
    required: &mut Vec<Value>,
    additional_props: &mut Option<Value>,
) {
    if let Some((_, val_ty)) = unwrap_map_type(ty) {
        let val_schema = build_field_type_schema(val_ty, index, consts, subst, defs, visiting);
        *additional_props = Some(val_schema);
        return;
    }

    if let Some(resolved) = resolve_root_type(ty, index, consts, subst, defs, visiting)
        && let Value::Object(obj) = resolved
    {
        if let Some(Value::Object(sub_props)) = obj.get("properties") {
            for (k, v) in sub_props {
                props.insert(k.clone(), v.clone());
            }
        }
        if let Some(Value::Array(sub_req)) = obj.get("required") {
            for r in sub_req {
                if !required.contains(r) {
                    required.push(r.clone());
                }
            }
        }
        if let Some(ap) = obj.get("additionalProperties") {
            *additional_props = Some(ap.clone());
        }
    }
}

fn build_enum_schema(
    item: &syn::ItemEnum,
    index: &CrateIndex,
    consts: &DiscoveredConstants,
    subst: &HashMap<String, Type>,
    defs: &mut BTreeMap<String, Value>,
    visiting: &mut HashSet<String>,
) -> Value {
    let enum_name = item.ident.to_string();
    let serde_container = parse_serde_attrs(&item.attrs);
    let doc_raw = extract_doc_string(&item.attrs);
    let parsed_doc = parse_doc_comment(&doc_raw);
    let as_str_map = extract_enum_as_str_map(index, &enum_name);

    let all_unit = item
        .variants
        .iter()
        .all(|v| matches!(v.fields, Fields::Unit));

    let mut obj = Map::new();
    obj.insert("title".into(), Value::String(enum_name));
    if !parsed_doc.summary.is_empty() {
        obj.insert("description".into(), Value::String(parsed_doc.summary));
    }

    if all_unit {
        let mut variants = Vec::new();
        for v in &item.variants {
            let vdoc = parse_doc_comment(&extract_doc_string(&v.attrs));
            let val_str = resolve_variant_wire_value(
                v,
                &as_str_map,
                serde_container.rename_all.as_deref(),
                &consts.const_ints,
            );
            let mut v_obj = Map::new();
            if !vdoc.summary.is_empty() {
                v_obj.insert("description".into(), Value::String(vdoc.summary));
            }
            if v.discriminant.is_some()
                && let Ok(num) = val_str.parse::<i64>()
            {
                v_obj.insert("type".into(), Value::String("integer".into()));
                v_obj.insert("enum".into(), json!([num]));
            } else {
                v_obj.insert("type".into(), Value::String("string".into()));
                v_obj.insert("enum".into(), json!([val_str]));
            }
            variants.push(Value::Object(v_obj));
        }
        obj.insert("oneOf".into(), Value::Array(variants));
        return Value::Object(obj);
    }

    // Data-carrying enum (`#[serde(untagged)]` or externally tagged)
    let mut variants = Vec::new();
    for v in &item.variants {
        let vdoc = parse_doc_comment(&extract_doc_string(&v.attrs));
        let v_schema = match &v.fields {
            Fields::Unit => json!({
                "type": "string",
                "enum": [v.ident.to_string()],
            }),
            Fields::Unnamed(unnamed) if unnamed.unnamed.len() == 1 => {
                let inner = &unnamed.unnamed[0].ty;
                let mut s = build_field_type_schema(inner, index, consts, subst, defs, visiting);
                if !vdoc.summary.is_empty() {
                    s = attach_description(s, &vdoc.summary);
                }
                s
            }
            Fields::Unnamed(unnamed) => {
                let items: Vec<Value> = unnamed
                    .unnamed
                    .iter()
                    .map(|f| build_field_type_schema(&f.ty, index, consts, subst, defs, visiting))
                    .collect();
                let mut s = json!({ "type": "array", "items": items });
                if !vdoc.summary.is_empty() {
                    s = attach_description(s, &vdoc.summary);
                }
                s
            }
            Fields::Named(named) => {
                let mut v_props = Map::new();
                let mut v_req = Vec::new();
                for f in &named.named {
                    let sf = parse_serde_attrs(&f.attrs);
                    if sf.skip || sf.skip_serializing {
                        continue;
                    }
                    let fname = sf
                        .rename
                        .unwrap_or_else(|| f.ident.as_ref().expect("named field").to_string());
                    let mut f_schema =
                        build_field_type_schema(&f.ty, index, consts, subst, defs, visiting);
                    let fdoc = parse_doc_comment(&extract_doc_string(&f.attrs));
                    if !fdoc.summary.is_empty() {
                        f_schema = attach_description(f_schema, &fdoc.summary);
                    }
                    if !sf.default && unwrap_option_type(&f.ty).is_none() {
                        v_req.push(Value::String(fname.clone()));
                    }
                    v_props.insert(fname, f_schema);
                }
                let mut m = Map::new();
                if !vdoc.summary.is_empty() {
                    m.insert("description".into(), Value::String(vdoc.summary.clone()));
                }
                m.insert("type".into(), Value::String("object".into()));
                m.insert("properties".into(), Value::Object(v_props));
                if !v_req.is_empty() {
                    m.insert("required".into(), Value::Array(v_req));
                }
                Value::Object(m)
            }
        };

        if serde_container.untagged {
            variants.push(v_schema);
        } else {
            let tag_name = v.ident.to_string();
            let mut wrap = Map::new();
            wrap.insert("title".into(), Value::String(tag_name.clone()));
            if !vdoc.summary.is_empty() {
                wrap.insert("description".into(), Value::String(vdoc.summary));
            }
            wrap.insert("type".into(), Value::String("object".into()));
            wrap.insert("properties".into(), json!({ tag_name.clone(): v_schema }));
            wrap.insert("required".into(), json!([tag_name]));
            variants.push(Value::Object(wrap));
        }
    }

    obj.insert("anyOf".into(), Value::Array(variants));
    Value::Object(obj)
}

fn make_nullable(schema: Value) -> Value {
    match schema {
        Value::Object(mut obj) => {
            if let Some(Value::String(t)) = obj.get("type").cloned() {
                obj.insert("type".into(), json!([t, "null"]));
                Value::Object(obj)
            } else if obj.contains_key("$ref") {
                json!({ "anyOf": [Value::Object(obj), { "type": "null" }] })
            } else {
                Value::Object(obj)
            }
        }
        other => other,
    }
}

fn attach_description(schema: Value, desc: &str) -> Value {
    match schema {
        Value::Object(mut obj) => {
            if obj.contains_key("$ref") {
                json!({
                    "description": desc,
                    "allOf": [Value::Object(obj)],
                })
            } else {
                obj.insert("description".into(), Value::String(desc.to_owned()));
                Value::Object(obj)
            }
        }
        Value::Bool(true) => json!({ "description": desc }),
        other => other,
    }
}

fn extract_type_args(args: &PathArguments) -> Vec<Type> {
    let PathArguments::AngleBracketed(ab) = args else {
        return Vec::new();
    };
    ab.args
        .iter()
        .filter_map(|arg| match arg {
            GenericArgument::Type(t) => Some(t.clone()),
            _ => None,
        })
        .collect()
}
