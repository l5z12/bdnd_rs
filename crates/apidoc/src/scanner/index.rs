//! Crate-wide Rust AST loader & structural index built with `syn`.
//!
//! Walks `src/lib.rs` (following `mod` declarations recursively) and indexes every struct, enum,
//! const, inherent `impl`, trait `impl`, free function, and `#[cfg(test)]` module along with its
//! exact Rust `module_path` and doc comments.

use crate::config::{CratePackageMeta, read_cargo_package_meta};
use crate::scanner::ast_util::{extract_doc_string, type_last_ident};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};
use syn::{Item, ItemConst, ItemEnum, ItemFn, ItemImpl, ItemMod, ItemStruct, Visibility};

#[derive(Debug, Clone)]
pub struct ModuleInfo {
    pub module_path: String,
    pub short_name: String,
    pub doc_raw: String,
    pub file_path: PathBuf,
}

#[derive(Debug, Clone)]
pub struct IndexedStruct {
    pub item: ItemStruct,
    pub module_path: String,
}

#[derive(Debug, Clone)]
pub struct IndexedEnum {
    pub item: ItemEnum,
    pub module_path: String,
}

#[derive(Debug, Clone)]
pub struct IndexedConst {
    pub item: ItemConst,
    pub module_path: String,
}

#[derive(Debug, Clone)]
pub struct IndexedImpl {
    pub item: ItemImpl,
    pub module_path: String,
}

#[derive(Debug, Clone)]
pub struct IndexedTraitImpl {
    pub trait_name: String,
    pub self_ty_name: String,
    pub item: ItemImpl,
    pub module_path: String,
}

#[derive(Debug, Clone)]
pub struct IndexedFn {
    pub item: ItemFn,
    pub module_path: String,
}

#[derive(Debug, Clone)]
pub struct IndexedTestMod {
    pub module_path: String,
    pub consts: Vec<ItemConst>,
    pub helper_fns: Vec<ItemFn>,
    pub test_fns: Vec<ItemFn>,
}

/// Complete AST index of a Rust crate.
#[derive(Debug, Default)]
pub struct CrateIndex {
    pub package: CratePackageMeta,
    pub crate_ident: String,
    pub modules: BTreeMap<String, ModuleInfo>,
    pub structs: HashMap<String, IndexedStruct>,
    pub struct_order: Vec<String>,
    pub enums: HashMap<String, IndexedEnum>,
    pub enum_order: Vec<String>,
    pub consts: Vec<IndexedConst>,
    pub inherent_impls: HashMap<String, Vec<IndexedImpl>>,
    pub trait_impls: Vec<IndexedTraitImpl>,
    pub free_fns: Vec<IndexedFn>,
    pub test_mods: Vec<IndexedTestMod>,
}

impl CrateIndex {
    /// Parse a Rust crate rooted at `crate_dir` (containing `Cargo.toml` and `src/`).
    pub fn load(crate_dir: &Path) -> Result<Self, String> {
        let package = read_cargo_package_meta(crate_dir);
        let crate_ident = if package.name.is_empty() {
            crate_dir
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("crate")
                .replace('-', "_")
        } else {
            package.name.replace('-', "_")
        };

        let mut index = Self {
            package,
            crate_ident: crate_ident.clone(),
            ..Self::default()
        };

        let src_dir = crate_dir.join("src");
        let root_file = if src_dir.join("lib.rs").exists() {
            src_dir.join("lib.rs")
        } else if src_dir.join("main.rs").exists() {
            src_dir.join("main.rs")
        } else {
            return Err(format!(
                "no src/lib.rs or src/main.rs found under {}",
                crate_dir.display()
            ));
        };

        index.parse_module_file(&root_file, &crate_ident, true)?;
        Ok(index)
    }

    fn parse_module_file(
        &mut self,
        file_path: &Path,
        module_path: &str,
        is_root: bool,
    ) -> Result<(), String> {
        let source = fs::read_to_string(file_path)
            .map_err(|err| format!("failed to read {}: {err}", file_path.display()))?;
        let parsed = syn::parse_file(&source)
            .map_err(|err| format!("failed to parse {}: {err}", file_path.display()))?;

        let doc_raw = extract_doc_string(&parsed.attrs);
        let short_name = module_path
            .rsplit("::")
            .next()
            .unwrap_or(module_path)
            .to_owned();
        self.modules.insert(
            module_path.to_owned(),
            ModuleInfo {
                module_path: module_path.to_owned(),
                short_name,
                doc_raw,
                file_path: file_path.to_path_buf(),
            },
        );

        let dir_for_submods = if is_root
            || file_path
                .file_name()
                .is_some_and(|n| n == "mod.rs" || n == "lib.rs" || n == "main.rs")
        {
            file_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .to_path_buf()
        } else {
            let stem = file_path
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or_default();
            file_path
                .parent()
                .unwrap_or_else(|| Path::new("."))
                .join(stem)
        };

        self.index_items(&parsed.items, module_path, &dir_for_submods)?;
        Ok(())
    }

    fn index_items(
        &mut self,
        items: &[Item],
        module_path: &str,
        submod_dir: &Path,
    ) -> Result<(), String> {
        for item in items {
            match item {
                Item::Struct(s) => {
                    let name = s.ident.to_string();
                    if !self.structs.contains_key(&name) {
                        self.struct_order.push(name.clone());
                    }
                    self.structs.insert(
                        name,
                        IndexedStruct {
                            item: s.clone(),
                            module_path: module_path.to_owned(),
                        },
                    );
                }
                Item::Enum(e) => {
                    let name = e.ident.to_string();
                    if !self.enums.contains_key(&name) {
                        self.enum_order.push(name.clone());
                    }
                    self.enums.insert(
                        name,
                        IndexedEnum {
                            item: e.clone(),
                            module_path: module_path.to_owned(),
                        },
                    );
                }
                Item::Const(c) => {
                    self.consts.push(IndexedConst {
                        item: c.clone(),
                        module_path: module_path.to_owned(),
                    });
                }
                Item::Impl(imp) => {
                    let Some(self_ty_name) = type_last_ident(&imp.self_ty) else {
                        continue;
                    };
                    if let Some((_, ref trait_path, _)) = imp.trait_ {
                        let trait_name = trait_path
                            .segments
                            .last()
                            .map(|s| s.ident.to_string())
                            .unwrap_or_default();
                        self.trait_impls.push(IndexedTraitImpl {
                            trait_name,
                            self_ty_name,
                            item: imp.clone(),
                            module_path: module_path.to_owned(),
                        });
                    } else {
                        self.inherent_impls
                            .entry(self_ty_name)
                            .or_default()
                            .push(IndexedImpl {
                                item: imp.clone(),
                                module_path: module_path.to_owned(),
                            });
                    }
                }
                Item::Fn(f) => {
                    self.free_fns.push(IndexedFn {
                        item: f.clone(),
                        module_path: module_path.to_owned(),
                    });
                }
                Item::Mod(m) => {
                    self.index_mod(m, module_path, submod_dir)?;
                }
                _ => {}
            }
        }
        Ok(())
    }

    fn index_mod(
        &mut self,
        item_mod: &ItemMod,
        parent_mod: &str,
        submod_dir: &Path,
    ) -> Result<(), String> {
        let mod_name = item_mod.ident.to_string();
        let child_path = format!("{parent_mod}::{mod_name}");

        if is_cfg_test(&item_mod.attrs) {
            if let Some((_, ref items)) = item_mod.content {
                let mut tmod = IndexedTestMod {
                    module_path: parent_mod.to_owned(),
                    consts: Vec::new(),
                    helper_fns: Vec::new(),
                    test_fns: Vec::new(),
                };
                for sub in items {
                    match sub {
                        Item::Const(c) => tmod.consts.push(c.clone()),
                        Item::Fn(f) => {
                            if is_test_fn(&f.attrs) {
                                tmod.test_fns.push(f.clone());
                            } else {
                                tmod.helper_fns.push(f.clone());
                            }
                        }
                        _ => {}
                    }
                }
                self.test_mods.push(tmod);
            }
            return Ok(());
        }

        if let Some((_, ref items)) = item_mod.content {
            let child_dir = submod_dir.join(&mod_name);
            let doc_raw = extract_doc_string(&item_mod.attrs);
            if !doc_raw.is_empty() {
                self.modules.insert(
                    child_path.clone(),
                    ModuleInfo {
                        module_path: child_path.clone(),
                        short_name: mod_name,
                        doc_raw,
                        file_path: child_dir.clone(),
                    },
                );
            }
            self.index_items(items, &child_path, &child_dir)?;
            return Ok(());
        }

        // External file module: `<submod_dir>/<mod_name>.rs` or `<submod_dir>/<mod_name>/mod.rs`
        let file_a = submod_dir.join(format!("{mod_name}.rs"));
        let file_b = submod_dir.join(&mod_name).join("mod.rs");
        if file_a.exists() {
            self.parse_module_file(&file_a, &child_path, false)?;
        } else if file_b.exists() {
            self.parse_module_file(&file_b, &child_path, false)?;
        }
        Ok(())
    }
}

/// Check if an item has `pub` visibility.
pub fn is_public(vis: &Visibility) -> bool {
    matches!(vis, Visibility::Public(_))
}

fn is_cfg_test(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        if !attr.path().is_ident("cfg") {
            return false;
        }
        let mut found = false;
        let _ = attr.parse_nested_meta(|meta| {
            if meta.path.is_ident("test") {
                found = true;
            }
            Ok(())
        });
        found
    })
}

fn is_test_fn(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| {
        attr.path()
            .segments
            .last()
            .is_some_and(|s| s.ident == "test")
    })
}
