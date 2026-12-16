/**
 * Hutao 插件入口
 * @since Beta v0.14.2
 */

import AbyssReq from "./request/abyssReq.js";
import CombatReq from "./request/combatReq.js";
import HutaoValid from "./utils/RawValidator.js";

const Hutao = {
  Abyss: AbyssReq,
  Combat: CombatReq,
  valid: HutaoValid,
};

export default Hutao;
