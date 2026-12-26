export interface CategoryMeta {
  match_key: string;
  short_label: string;
  group: string;
  description?: string;
}

export interface ArtifactHash {
  name: string;
  sha256: string;
}

export interface SiteWarning {
  title?: string;
  message: string;
  level?: string;
  dismissible?: boolean;
}

export interface ProfileSpec {
  id: string;
  name: string;
  host: string;
  user_agent_example: string;
  cookies: string;
  signing_scheme: string;
  auto_query_params: string[];
  description: string;
}

export interface TokenSpec {
  id: string;
  name: string;
  stage: number;
  stage_label: string;
  ty: string;
  encoding: string;
  produced_by: string;
  produced_by_endpoint?: string | null;
  consumed_by: string[];
  example: string;
  description: string;
}

export interface ConstSpec {
  id: string;
  name: string;
  rust_path: string;
  value: string;
  ty: string;
  group: string;
  ref_addr: string;
  description: string;
}

export interface EncodingSpec {
  id: string;
  name: string;
  rust_type: string;
  rule: string;
  example_input: string;
  example_wire: string;
}

export interface TypeSchemaSpec {
  id: string;
  name: string;
  rust_path: string;
  description: string;
  schema: JsonSchemaNode;
}

export interface TestVector {
  inputs: Record<string, string>;
  outputs: Record<string, string>;
}

export interface AlgorithmSpec {
  id: string;
  name: string;
  rust_name?: string;
  summary: string;
  remarks?: string | null;
  formula: string;
  constants: Record<string, string>;
  ref_addr: string;
  test_vector: TestVector;
}

export interface WorkflowStep {
  order: number;
  title: string;
  endpoint_id?: string | null;
  detail: string;
  produces: string[];
}

export interface WorkflowSpec {
  id: string;
  name: string;
  summary: string;
  steps: WorkflowStep[];
}

export type ParamLocation =
  | "fixed_query"
  | "query"
  | "header"
  | "form"
  | "json_body"
  | "raw_bytes";

export type ValueSource =
  | { kind: "user_input" }
  | { kind: "constant"; value: string }
  | { kind: "const_ref"; const_id: string }
  | { kind: "token"; token_id: string }
  | { kind: "produced_by"; endpoint_id: string; field: string }
  | { kind: "computed_by"; algorithm_id: string };

export interface ParamSpec {
  name: string;
  location: ParamLocation;
  ty: string;
  encoding: string;
  required: boolean;
  source: ValueSource;
  example: string;
  description: string;
}

export interface ResponseCodeDoc {
  code: string;
  description: string;
}

export interface WireExample {
  method: string;
  logical_url: string;
  full_url: string;
  headers: [string, string][];
  body_content_type?: string | null;
  body_preview?: string | null;
}

export interface JsonSchemaNode {
  title?: string;
  description?: string;
  type?: string | string[];
  format?: string;
  $ref?: string;
  required?: string[];
  properties?: Record<string, JsonSchemaNode>;
  items?: JsonSchemaNode;
  anyOf?: JsonSchemaNode[];
  oneOf?: JsonSchemaNode[];
  enum?: unknown[];
  additionalProperties?: boolean | JsonSchemaNode;
  definitions?: Record<string, JsonSchemaNode>;
}

export interface EndpointSpec {
  id: string;
  name: string;
  category: string;
  status: string;
  method: string;
  profile: string;
  path: string;
  summary: string;
  remarks?: string | null;
  returns?: string | null;
  responses?: ResponseCodeDoc[];
  see_also?: string[];
  ref_addr: string;
  source_bins: string;
  required_tokens: string[];
  params: ParamSpec[];
  response_fields: string[];
  response_schema?: JsonSchemaNode | null;
  response_example?: unknown | null;
  wire_example?: WireExample | null;
  rust_snippet?: string | null;
}

export interface ProtocolSpec {
  title: string;
  brand?: string;
  logo?: string;
  repository?: string;
  crate_name?: string;
  client_version: string;
  sdk_version: string;
  kernel_version: string;
  artifacts: ArtifactHash[];
  warnings?: SiteWarning[];
  category_meta?: CategoryMeta[];
  ref_aliases?: Record<string, string>;
  var_aliases?: Record<string, string>;
  show_typed_status?: boolean;
  ignored_vars?: string[];
  profiles: ProfileSpec[];
  tokens: TokenSpec[];
  constants: ConstSpec[];
  encodings: EncodingSpec[];
  schemas?: TypeSchemaSpec[];
  algorithms: AlgorithmSpec[];
  workflows: WorkflowSpec[];
  endpoints: EndpointSpec[];
}

export interface CategoryGroup {
  num: number;
  slug: string;
  raw: string;
  name: string;
  fullLabel: string;
  shortLabel: string;
  group: string;
  description: string;
  endpoints: EndpointSpec[];
  typedCount: number;
}

export interface VarProducerRef {
  endpoint: EndpointSpec;
  field: string;
}

export interface VarConsumerRef {
  endpoint: EndpointSpec;
  param: string;
  location: ParamLocation;
}

export interface VarSchemaRef {
  schema: TypeSchemaSpec;
  field: string;
}

export interface SharedVar {
  id: string;
  aliases: string[];
  producers: VarProducerRef[];
  consumers: VarConsumerRef[];
  schemas: VarSchemaRef[];
  hasFlow: boolean;
  endpointCount: number;
  tokenId?: string;
}

export interface ParsedRoute {
  kind:
    | "overview"
    | "quickstart"
    | "profiles"
    | "tokens"
    | "variables"
    | "constants"
    | "encodings"
    | "schemas"
    | "algorithms"
    | "workflows"
    | "endpoints"
    | "typed"
    | "category"
    | "endpoint";
  arg: string;
}

declare global {
  interface Window {
    APIDOC_CALCULATOR?: {
      render: (mount: HTMLElement, spec: ProtocolSpec) => void;
    };
  }
}
