/**
 * WIKI 料理与食谱数据
 * @since Beta v0.14.2
 */

import wikiFood from "../../../WIKI/material/food.json" with { type: "json" };
import wikiFoodRecipe from "../../../WIKI/material/foodRecipe.json" with { type: "json" };

/**
 * WIKI 料理数据
 * @since Beta v0.14.2
 */
export const WikiFoodData: Array<TGApp.App.Material.WikiFood> = <
  Array<TGApp.App.Material.WikiFood>
>wikiFood;

/**
 * WIKI 料理食谱数据
 * @since Beta v0.14.2
 */
export const WikiFoodRecipeData: Array<TGApp.App.Material.WikiFoodRecipe> = wikiFoodRecipe;

const wikiFoodMap: ReadonlyMap<number, TGApp.App.Material.WikiFood> = new Map(
  WikiFoodData.map((food): [number, TGApp.App.Material.WikiFood] => [food.id, food]),
);
const wikiFoodRecipeMap: ReadonlyMap<number, TGApp.App.Material.WikiFoodRecipe> = new Map(
  WikiFoodRecipeData.map((recipe): [number, TGApp.App.Material.WikiFoodRecipe] => [
    recipe.id,
    recipe,
  ]),
);
const wikiFoodRecipeByFoodIdMap: ReadonlyMap<number, TGApp.App.Material.WikiFoodRecipe> = (() => {
  const map = new Map<number, TGApp.App.Material.WikiFoodRecipe>();
  for (const recipe of WikiFoodRecipeData) {
    const { variants } = recipe;
    const foodIds = [
      variants.strange,
      variants.normal,
      variants.delicious,
      ...variants.special.map((special) => special.foodId),
    ];
    for (const foodId of foodIds) {
      if (foodId !== undefined) map.set(foodId, recipe);
    }
  }
  return map;
})();

/**
 * 根据 ID 获取 WIKI 料理数据
 * @since Beta v0.11.3
 * @param id - 料理 ID
 * @returns 料理数据；未找到时为 undefined
 */
export function getWikiFoodById(id: number): TGApp.App.Material.WikiFood | undefined {
  return wikiFoodMap.get(id);
}

/**
 * 根据 ID 获取 WIKI 料理食谱数据
 * @since Beta v0.11.2
 * @param id - 食谱 ID
 * @returns 食谱数据；未找到时为 undefined
 */
export function getWikiFoodRecipeById(id: number): TGApp.App.Material.WikiFoodRecipe | undefined {
  return wikiFoodRecipeMap.get(id);
}

/**
 * 根据料理 ID 获取对应的 WIKI 料理食谱数据
 * @since Beta v0.11.2
 * @param id - 料理 ID
 * @returns 食谱数据；未找到或索引不一致时为 undefined
 */
export function getWikiFoodRecipeByFoodId(
  id: number,
): TGApp.App.Material.WikiFoodRecipe | undefined {
  const food = getWikiFoodById(id);
  if (food?.recipeId === undefined) return undefined;
  const recipe = wikiFoodRecipeByFoodIdMap.get(id);
  return recipe?.id === food.recipeId ? recipe : undefined;
}
