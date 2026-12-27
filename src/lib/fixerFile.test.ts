// Which file of a fixer's GameBanana page gachamod runs: file lists as the pages had them in December 2026.
import { describe, expect, it } from "vitest";
import { fixerFile, type GbFile, type GbMod } from "./gamebanana";

const page = (...files: Array<[name: string, added: string, description?: string]>) =>
  ({ files: files.map(([name, added, description = ""], id) => ({ id, name, description, added: Date.parse(`${added}Z`) / 1000, archived: false }) as GbFile) }) as GbMod;
const pick = (p: GbMod) => fixerFile(p)?.name;

describe("the file of a fixer's page that runs", () => {
  it("is the program, when the script it's made from was posted after it", () => {
    expect(pick(page(["gifixversion72.exe", "2026-11-06T08:02:39", "Exe for fix (if you don't know which to get, use this one)"], ["gifixversion72.zip", "2026-11-06T08:03:22", "Source code"]))).toBe("gifixversion72.exe");
    expect(pick(page(["hsr_fix33d.exe", "2025-06-10T21:58:05", "3.3D Executable"], ["hsr_fix33d.zip", "2025-06-10T21:58:08", "3.3D Source Code"], ["old_version_4d378.zip", "2025-05-25T11:41:09", "Old Script Version"]))).toBe("hsr_fix33d.exe");
    expect(pick(page(["source_f.zip", "2026-03-28T11:27:55", "Source code"], ["efmi_fix_f.exe", "2026-03-28T11:28:23", ".exe, if you don't how to use python files"]))).toBe("efmi_fix_f.exe");
  });

  it("can be told apart by what the author says about two archives", () => {
    expect(pick(page(["hsr_convert_c.zip", "2025-06-09T10:35:53", "Executable"], ["hsr_convert_c_4998d.zip", "2025-06-09T10:36:00", "Python Source Code"]))).toBe("hsr_convert_c.zip");
  });

  it("is the newest of several versions, and never an older program over a newer script", () => {
    expect(pick(page(["ae12_v4.zip", "2026-04-20T02:36:41"], ["ae12_v6.zip", "2026-04-20T03:51:32"], ["ae12_v7.zip", "2026-04-20T04:38:04"]))).toBe("ae12_v7.zip");
    expect(pick(page(["fix71.exe", "2026-09-23T08:00:00"], ["fix72.zip", "2026-11-06T08:00:00", "Source code"]))).toBe("fix72.zip");
    expect(pick(page(["fix_rabbitmods.zip", "2026-06-07T22:31:29", "python script"]))).toBe("fix_rabbitmods.zip");
    expect(fixerFile(page())).toBeNull();
  });
});
