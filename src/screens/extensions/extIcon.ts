import type { IconName } from "../../ui/Icon";
import { ICONS } from "../../ui/icons";

/** An icon name a package picked, if the app has it. */
export const extIcon = (name: string | null | undefined, fallback: IconName = "puzzle"): IconName => (name && Object.hasOwn(ICONS, name) ? name as IconName : fallback);
