/**
 * 校验 Schema 数据
 * @since Beta v0.14.2
 */

import type { Schema } from "ajv";

import schemaUiaf from "../../schema/uiaf-schema.json" with { type: "json" };
import schemaUigf from "../../schema/uigf-schema.json" with { type: "json" };
import schemaUigf4 from "../../schema/uigf4-schema.json" with { type: "json" };

/**
 * UIAF 校验 Schema
 * @since Beta v0.14.2
 */
export const UiafSchema: Schema = schemaUiaf;

/**
 * UIGF 校验 Schema
 * @since Beta v0.14.2
 */
export const UigfSchema: Schema = schemaUigf;

/**
 * UIGF4 校验 Schema
 * @since Beta v0.14.2
 */
export const Uigf4Schema: Schema = schemaUigf4;
