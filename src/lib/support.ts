// The tip jar and the monthly tier. Help menu, Settings > About, and the palette all open these pages.
import { errorText, shell } from "./api";
import { toast } from "../ui/toast";

export const KOFI_URL = "https://ko-fi.com/aanimal";
export const KOFI_TIERS_URL = "https://ko-fi.com/aanimal/tiers";

export const openKofi = () => void shell.openUrl(KOFI_URL).catch((e) => toast(errorText(e), true));
export const openKofiTiers = () => void shell.openUrl(KOFI_TIERS_URL).catch((e) => toast(errorText(e), true));
