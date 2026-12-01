/**
 * WIKI 圣遗物数值数据
 * @since Beta v0.14.2
 */

import wikiRelicMainLv from "../../../WIKI/relic/MainLv.json" with { type: "json" };
import wikiRelicMainProp from "../../../WIKI/relic/MainProp.json" with { type: "json" };
import wikiRelicSubProp from "../../../WIKI/relic/SubProp.json" with { type: "json" };

/**
 * 圣遗物主词条等级数据
 * @since Beta v0.14.2
 */
export const wrMainLv: TGApp.App.Relic.MainLv = wikiRelicMainLv;

/**
 * 圣遗物主词条数据
 * @since Beta v0.14.2
 */
export const wrMainProp: TGApp.App.Relic.MainProp = wikiRelicMainProp;

/**
 * 圣遗物副词条数据
 * @since Beta v0.14.2
 */
export const wrSub: TGApp.App.Relic.SubProp = wikiRelicSubProp;
