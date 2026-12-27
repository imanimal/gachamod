// Demo handlers for the LIBRARY area's commands (lib/api/library.ts): mods, characters, trash and profiles, kept in
// demoDb so other areas' demos see the same library. Mods, previews, submitters and character icons are real
// GameBanana entries (fetched 2026-11-13), so "Open on GameBanana" leads somewhere. Owner: LIBRARY area.
import { firstScenario, placedScene } from "./scenario";
import { demoEmit, registerDemo } from "../tauri";
import type { Character, ForeignImport, Split, SplitsDone, ForeignInfo, ModChange, ModEntry, ModState, ModStates, OwnedImport, Profile, ProfilePatch, ProfileVersion, StateChange } from "../api/types";
import type { ArchiveEntry, CharacterRef, DeletedProfile, MetaPatch, ModPart, ProfileSnapshot, SwitchReport, TrashEntry } from "../api/library";
import { codeSeeds, codeSwitched } from "./code";
import { demoCount, demoDb, demoId, demoNow, demoStock, demoWait, gameHooks, versionPicks } from "./db";
import { USUAL_LOOK, outfitFromNames, outfitsOf } from "../outfits";

const SS = "https://images.gamebanana.com/img/ss/mods/";
const ICO = "https://images.gamebanana.com/img/ico/ModCategory/";

// [GameBanana mod id, name, character, submitter, preview file, version, added, updated]
type Seed = [number, string, string, string, string, string, number, number];

const ZZZ: Seed[] = [
  [537300, "Ellen Thicc & Simple", "Ellen Joe", "makosato", "530-90_66c815328eda2.jpg", "2", 1724388893, 1724388893],
  [574394, "The troubles of a shark", "Ellen Joe", "[Ash]", "530-90_6a22cd2986cf0.jpg", "2", 1739159141, 1767188116],
  [568002, "Ellen - Back to Black", "Ellen Joe", "Proxy Index", "530-90_678081fdda6dc.jpg", "1.2", 1736475267, 1741301032],
  [599335, "Ellen Joe shark hoodie tweak", "Ellen Joe", "qventurine", "530-90_684581564ea02.jpg", "", 1749385600, 1749385600],
  [563440, "Soul Vessel Miyabi", "Hoshimi Miyabi", "Ceeji", "530-90_6765ca3ad1078.jpg", "", 1734724716, 1734798831],
  [601544, "Sweety Miyabi", "Hoshimi Miyabi", "Desu4Ever", "530-90_68664ea6bbe54.jpg", "1.1 hotfix 2", 1750347589, 1753201501],
  [565171, "Miyabi 2B Outfit", "Hoshimi Miyabi", "FleurNaive", "530-90_676fd8c319fc1.jpg", "", 1735343860, 1735383449],
  [583065, "An Ordinary Day Jane Doe", "Jane Doe", "CompanyCommander", "530-90_67dea87da3348.jpg", "2.5.1", 1742645675, 1767712969],
  [543851, "Jacketless Jane", "Jane Doe", "Xsolaris", "530-90_66f065ae2a5f5.jpg", "v1.1", 1727031241, 1728575700],
  [687961, "John Doe", "Jane Doe", "scopeophilia", "530-90_6a3871fa8d7b0.jpg", "", 1782084988, 1782084988],
  [533514, "Zhu Yuan Fashion girl", "Zhu Yuan", "kongxinrumeng", "530-90_66b215eeafb02.jpg", "", 1722948603, 1722948603],
  [544174, "Gym Zhu Yuan", "Zhu Yuan", "bannanasplit", "530-90_66f2b42ed304e.jpg", "", 1727181998, 1727181998],
  [549230, "Objectively Better Burnice", "Burnice White", "Xsolaris", "530-90_67117af12bddf.jpg", "1.2", 1729198927, 1735836926],
  [605681, "Operation Yum Burnice", "Burnice White", "Selrew", "530-90_686d438db8eaa.jpg", "0.1.3", 1751991700, 1770726825],
  [558182, "Dark Yanagi", "Yanagi Tsukishiro", "teemkk", "530-90_67491d283ecb2.jpg", "4.4", 1732517244, 1749681935],
  [609502, "Miasmic Hunter Yanagi", "Yanagi Tsukishiro", "Lagspike", "530-90_6884fb618e446.jpg", "", 1753543721, 1753633352],
  [575138, "Astra's Miku cosplay", "Astra Yao", "iiPegon", "530-90_67ae7a7a03a57.jpg", "1.2", 1739488549, 1739572266],
  [571459, "Casual Astra", "Astra Yao", "jussiemeow", "530-90_67960e8259f0e.jpg", "", 1737887417, 1737892079],
  [655623, "Poofier Chandelier Astra", "Astra Yao", "emsterchu", "530-90_699d20daf210f.jpg", "", 1771905291, 1771905291],
  [578089, "Evelyn short formal dress", "Evelyn Chevalier", "DaisyMeow", "530-90_67c050674874a.jpg", "", 1740657040, 1741012955],
  [576030, "Sanguine Evelyn", "Evelyn Chevalier", "Ceeji", "530-90_67b26d6aaa2af.jpg", "", 1739747123, 1739747123],
  [534637, "Belle High Waisted", "Belle", "makosato", "530-90_6a4f2febf3dbc.jpg", "8", 1723360809, 1783866381],
  [568855, "Belle Schoolgirl", "Belle", "Desu4Ever", "530-90_678635341beda.jpg", "1.3", 1736847995, 1737646584],
  [540496, "Nicole High Waisted", "Nicole Demara", "makosato", "530-90_68d63656ed112.jpg", "2", 1725629636, 1758869317],
  [547826, "Nicole NEPS", "Nicole Demara", "ArcDestiny", "530-90_6795da449fdb1.jpg", "1.5", 1728626281, 1737873734],
  [605063, "Nicole Cunning Cutie RECOLORED", "Nicole Demara", "Jagomatic", "530-90_6869643d471b2.jpg", "", 1751741057, 1751741057],
];

const GI: Seed[] = [
  [482033, "Winter Furina", "Furina", "mimo4e", "530-90_656a73f24c539.jpg", "", 1701477971, 1703140941],
  [478481, "Furina: Focalors", "Furina", "Lumine_", "530-90_654edf3d68d0e.jpg", "5", 1699667525, 1700105368],
  [420426, "Playable Boss Raiden Shogun Outfit", "Raiden Shogun", "Moonling", "530-90_656d44b6cb3e6.jpg", "2.0", 1672727984, 1701662100],
  [491724, "Hacker Raiden Shogun", "Raiden Shogun", "DasBirb", "530-90_65af3ba15e511.jpg", "2.1", 1705983075, 1732112969],
  [483004, "Hu Tao Summer Collab Outfit", "Hu Tao", "DasBirb", "530-90_67020b6cb90ad.jpg", "2.0", 1702028903, 1728188793],
  [499718, "Adeptus Hu Tao", "Hu Tao", "mimo4e", "530-90_65eb6204021ed.jpg", "", 1709925436, 1713633873],
  [509492, "Arlecchino Boss Mod", "Arlecchino", "Aiui", "530-90_662a9cd96e1ca.jpg", "V4", 1714059631, 1714195006],
  [509289, "Arlecchino Maid Mod", "Arlecchino", "Aiui", "530-90_6628d6b0d730e.jpg", "", 1713952794, 1713952794],
  [477287, "Nahida Princess of Surasthana", "Nahida", "xxzero", "530-90_656d717bf1b26.jpg", "0.1", 1699003048, 1712634690],
  [449990, "SummerNahida", "Nahida", "NT.PLS", "530-90_648aedbe30602.jpg", "v1.2", 1686750761, 1693829837],
  [431511, "Yelan as Kafka", "Yelan", "voidnon", "530-90_66e887fbec50c.jpg", "", 1678497095, 1726515296],
  [476410, "Office Yelan", "Yelan", "Astutes", "530-90_653e3e22191bf.jpg", "3.0", 1698578006, 1698578006],
];

const WW: Seed[] = [
  [530382, "Changli queen", "Changli", "Sarnya", "530-90_66a1a35936445.jpg", "1.1.1", 1721864305, 1721908992],
  [530696, "Chang Li Swimwear", "Changli", "gu_jun", "530-90_66a3021e03e3c.jpg", "1.21", 1721959024, 1722168679],
  [573664, "Beach Walk Camellya", "Camellya", "zhishixuebao", "530-90_67a90076b62ee.jpg", "V2.8", 1738859005, 1763829807],
  [555933, "Camellya Rozen 2tone", "Camellya", "Ceeji", "530-90_67379e3a0ccf3.jpg", "", 1731698464, 1731698464],
  [554340, "Ocean Blues Shorekeeper", "Shorekeeper", "mimo4e", "530-90_672e4b01c926a.jpg", "", 1731087119, 1737632171],
  [589147, "Laevatain Shorekeeper", "Shorekeeper", "Ceeji", "530-90_6802e85208bc1.jpg", "", 1745021475, 1745021475],
  [566908, "Figurine Carlotta", "Carlotta", "Ceeji", "530-90_677acf3f88cc7.jpg", "", 1736006209, 1736102978],
  [567381, "Coven Carlotta", "Carlotta", "Ceeji", "530-90_677c20a39bd3c.jpg", "", 1736188767, 1736188767],
];

// GameBanana character categories: [name, category id, icon file]
type CharSeed = [string, number, string];

const ZZZ_CHARS: CharSeed[] = [["Alexandrina Sebastiane", 30335, "68801f7c58e90.png"], ["Alice Thymefield", 38196, "68801f9b72225.png"], ["Anby Demara", 30336, "68801f9677d60.png"], ["Anton Ivanov", 30337, "68801f913ebfd.png"], ["Aria", 43004, "69838c9148df6.png"], ["Asaba Harumasa", 34036, "68801f84a739f.png"], ["Astra Yao", 34740, "6880201ac98e0.png"], ["Banyue", 41775, "6942f059d98a8.png"], ["Belle", 30334, "6880202023af0.png"], ["Ben Bigger", 30338, "68802025154a2.png"], ["Billy Kid", 30339, "6880202dd005a.png"], ["Burnice White", 32531, "6880203460d5d.png"], ["Caesar King", 32164, "6880203cc8387.png"], ["Cissia", 44398, "69c2e55b52ac8.png"], ["Claret Flint", 49001, "6a9d066da1f66.png"], ["Corin Wickes", 30340, "68802042411e5.png"], ["Dialyn", 41303, "6927284c29db9.png"], ["Ellen Joe", 30341, "68802045acf1f.png"], ["Evelyn Chevalier", 35123, "68802049b9df6.png"], ["Grace Howard", 30342, "6880204e4ab41.png"], ["Hoshimi Miyabi", 30579, "688020525e72e.png"], ["Hugo Vlad", 36836, "68802167b1f68.png"], ["Jane Doe", 30580, "6880216d8ef4e.png"], ["Ju Fufu", 37309, "6880218846023.png"], ["Koleda Belobog", 30343, "6880218e23b76.png"], ["Komano Manato", 40360, "68efc6b2b9a84.png"], ["Lighter", 33590, "6880219895db1.png"], ["Lucia Elowen", 40361, "68efc6a1177c8.png"], ["Luciana de Montefio", 30344, "6880219faadde.png"], ["Nangong Yu", 43311, "698e402d068a1.png"], ["Nekomiya Mana", 30345, "688021a8820be.png"], ["Nicole Demara", 30346, "688021b432ccd.png"], ["Norma Hollowell", 46552, "6a304901415ff.png"], ["Orphie Magnusson", 39946, "68d99a45ce153.png"], ["Pan Yinhu", 37308, "6880225a3a33c.png"], ["Phoenix Reffaella", 50547, "6ad824fcd2d32.png"], ["Piper Wheel", 30347, "68802260a03a1.png"], ["Promeia", 45448, "69fb61f79964f.png"], ["Pulchra Fellini", 35673, "68802267199f2.png"], ["Pyrois", 46646, "6a32cb4a6ed78.png"], ["Qingyi", 30578, "688022732c334.png"], ["Remielle Dan", 47714, "6a68e4b7a6ab0.png"], ["Roxy Ifrita Pryce", 49002, "6a9d06e5181aa.png"], ["Seed", 39338, "68be341ee0016.png"], ["Seth Lowell", 30577, "6880227aea7f7.png"], ["Severian Lowell", 50548, "6ad8256e398be.png"], ["Sigrid de L'Azur", 47715, "6a68e57e738cd.png"], ["Soldier 0 Anby", 35835, "688022812533e.png"], ["Soldier 11", 30348, "688020d182d71.png"], ["Soukaku", 30349, "688020d8b0588.png"], ["Starlight Billy", 46113, "6a1b3972a44fb.png"], ["Sunna", 43003, "69838c7f0b539.png"], ["Trigger", 36133, "688020e4257b1.png"], ["Velina Airgid", 46553, "6a3049153ba47.png"], ["Vivian Banshee", 36560, "688020fed3d80.png"], ["Von Lycaon", 30309, "68802109702bf.png"], ["Wise", 30316, "6880211ae3df6.png"], ["Yanagi Tsukishiro", 33018, "688021362ae6a.png"], ["Ye Shunguang", 42116, "69556970f28e6.png"], ["Yidhari Murphy", 40880, "690b8e4d43c77.png"], ["Yixuan", 37289, "6880212c0ae1e.png"], ["Yuzuha Ukinami", 38177, "688020f7c4ca0.png"], ["Zhao", 42118, "69556969eb1ee.png"], ["Zhu Yuan", 30350, "6880215c7dd3d.png"]];

const GI_CHARS: CharSeed[] = [["Aether", 19510, "699334094eb4e.png"], ["Arlecchino", 28961, "69932d67618a3.png"], ["Chasca", 33346, "69932db235576.png"], ["Citlali", 32438, "69932ddfa4c9f.png"], ["Clorinde", 29719, "69932de9f269c.png"], ["Columbina", 42455, "69932dfea0fac.png"], ["Eula", 19481, "69932e652c5b5.png"], ["Furina", 25471, "69932e994a69a.png"], ["Ganyu", 19483, "69932eae9695e.png"], ["Hu Tao", 19485, "69932ec3bbbdc.png"], ["Kaedehara Kazuha", 19486, "699332f650bbf.png"], ["Kamisato Ayaka", 19488, "6993330145d9c.png"], ["Keqing", 19490, "69932f38b093a.png"], ["Klee", 19491, "69932f5fd73b2.png"], ["Lumine", 19763, "69933429707b7.png"], ["Mavuika", 31621, "69932fcd359d0.png"], ["Nahida", 20058, "69932ff7540e5.png"], ["Navia", 26790, "69933001a1776.png"], ["Neuvillette", 25403, "699330164c084.png"], ["Nilou", 19495, "6993302093723.png"], ["Raiden Shogun", 19498, "699333314a08a.png"], ["Shenhe", 19503, "699330838b99c.png"], ["Skirk", 37532, "6993309b02d21.png"], ["Varesa", 35962, "699330ced3655.png"], ["Venti", 19340, "699330d8cecfc.png"], ["Xianyun", 27548, "69933102893b8.png"], ["Xiao", 19512, "6993310d13de9.png"], ["Yae Miko", 19515, "6993334985ffb.png"], ["Yelan", 19517, "6993314e83bf5.png"], ["Zhongli", 18989, "699331704ff9b.png"]];

const WW_CHARS: CharSeed[] = [["Aemeath", 43048, "69857299638aa.png"], ["Augusta", 39143, "69cd42cb12c57.png"], ["Camellya", 33179, "675b7f303af84.png"], ["Cantarella", 36003, "6812a36c23457.png"], ["Carlotta", 34264, "6812a3cf60524.png"], ["Cartethyia", 37392, "686f2a0b0506c.png"], ["Changli", 30265, "6683c68095b05.png"], ["Chisa", 41155, "69cd42d7aa81e.png"], ["Ciaccona", 36990, "686f2a130c551.png"], ["Encore", 30253, "6683c41aafe7c.png"], ["Galbrena", 40281, "69cd42fc3a18f.png"], ["Iuno", 39624, "69cd42f1bd149.png"], ["Jinhsi", 30264, "6683c65ae3201.png"], ["Jiyan", 30256, "6683c4cec9dfe.png"], ["Lupa", 37891, "686f2a1a391f8.png"], ["Phoebe", 35119, "6812a40cb85a4.png"], ["Phrolova", 38371, "68ab24ab15f8f.png"], ["Rover Female", 30250, "6683c35cd412e.png"], ["Rover Male", 30249, "6683c30d33704.png"], ["Sanhua", 30252, "6683c3d32a078.png"], ["Shorekeeper", 32220, "66f8c47b49ee8.png"], ["Verina", 30248, "6683c2db4c218.png"], ["Yinlin", 30261, "6683c5b7aea39.png"], ["Zani", 36665, "6812a2f8ddacc.png"], ["Zhezhi", 30472, "66bdde0a65151.png"]];

// Star Rail, Endfield and HI3 (fetched 2026-12-21, mods without a content rating), so every game page's pictures can be
// taken from the demo (docs/brand/capture.mjs).
const HSR: Seed[] = [
  [547745, "Night Raven - Robin", "Robin", "Ruri Usagi", "530-90_67084096efdd5.jpg", "", 1728594159, 1774469474],
  [548670, "Fallen Dove Robin", "Robin", "Ceeji", "530-90_670db0741164c.jpg", "", 1728950470, 1729203619],
  [545664, "Pink Lotus Robin", "Robin", "Ruri Usagi", "530-90_66fb207f9cd17.jpg", "2.6 fix", 1727734189, 1774469378],
  [509728, "Voidblade Suit: An Acheron Outfit Mod", "Acheron", "ClairGundhildr", "530-90_662be5fc087a2.jpg", "1.151", 1714153223, 1741832054],
  [505181, "Aqueous Springtide HoT on Acheron", "Acheron", "Set__", "530-90_660f02d4f2f41.jpg", "", 1712262988, 1715710902],
  [508460, "Trailblaze Dress: A Stelle Outfit Mod", "Stelle", "ClairGundhildr", "530-90_66299031c1a10.jpg", "1.11", 1713634747, 1741832118],
  [562299, "station skater stelle (6 toggles + menu)", "Stelle", "kaichume", "530-90_675e64c8d0ec5.jpg", "ver. 3", 1734239545, 1784596393],
  [558045, "Ruan Mei in Red", "Ruan Mei", "Ruri Usagi", "530-90_6743748113cc7.jpg", "", 1732474376, 1774469496],
  [551642, "Overclocked Kafka", "Kafka", "Ceeji", "530-90_671ebad509a53.jpg", "", 1730067933, 1781965436],
  [555327, "march 7th winter date {3 toggles}", "March 7th", "kaichume", "530-90_6733f2ee84802.jpg", "", 1731457868, 1794020442],
  [565197, "Immortalized Fugue", "Fugue", "Ceeji", "530-90_676f68b6a551b.jpg", "", 1735354911, 1781965348],
  [509661, "Himeko Summer", "Himeko", "FilSouza", "530-90_6886fa3598619.jpg", "2.0", 1714126218, 1753676625],
];

const HSR_CHARS: CharSeed[] = [["Acheron", 28483, "668e0fd6a4e83.png"], ["Aglaea", 35071, "67acc47462a31.png"], ["Aha", 51354, "6af4c7008fbbf.png"], ["Anaxa", 36669, "6812db73a3b4f.png"], ["Archer", 38053, "69a9e13f3199b.png"], ["Argenti", 26599, "668e100b2b167.png"], ["Arlan", 22804, "668e102eeef9d.png"], ["Ashveil", 44389, "69c21c4dd5f03.png"], ["Asta", 22805, "668e104a18410.png"], ["Aventurine", 28489, "668e130a4da13.png"], ["Aventurine Waveflair", 48597, "6a8c2e899eda0.png"], ["Bailu", 22806, "668e1374b26ed.png"], ["Black Swan", 27627, "668e1573872d8.png"], ["Blade", 23977, "668e15a1bf506.png"], ["Boothill", 30326, "668e15c6e96cf.png"], ["Bronya", 22807, "668e15e605c46.png"], ["Caelus", 22825, "668e161dbe654.png"], ["Castorice", 36361, "67ff26fe05f76.png"], ["Cerydra", 38869, "68be335779d4f.png"], ["Cipher", 37299, "6844810921bfb.png"], ["Clara", 22808, "668e16642a829.png"], ["Cyrene", 40903, "690d53d4efc8a.png"], ["Dan Heng", 22809, "668e167e341b9.png"], ["Dan Heng Imbibitor Lunae", 23979, "668e1a68d5ca4.png"], ["Dan Heng Permansor Terrae", 43947, "69aa3c0320dfa.png"], ["Dr. Ratio", 26949, "668e16af92cfa.png"], ["Evanescia", 45144, "69eb882d08ca9.png"], ["Evernight", 39800, "69a9e1393faa5.png"], ["Feixiao", 31814, "66e0607e372e9.png"], ["Firefly", 29991, "668e16ecf2681.png"], ["Fu Xuan", 23978, "668e171211c43.png"], ["Fugue", 33640, "6787325304da1.png"], ["Gallagher", 28490, "668e172ba299e.png"], ["Gepard", 22810, "668e174726d85.png"], ["Gilgamesh", 47574, "6a62da2404b1e.png"], ["Guinaifen", 25645, "668e17860d483.png"], ["Hanya", 26600, "668e17b1d0ff4.png"], ["Herta", 22811, "668e17d2a38d2.png"], ["Himeko", 22812, "668e17e973575.png"], ["Himeko Nova", 47502, "6a5e77a8bcb26.png"], ["Hook", 22813, "668e180043e2d.png"], ["Huohuo", 26330, "668e18192eaf4.png"], ["Hyacine", 36978, "6844823a619b6.png"], ["Hysilens", 38868, "689c28d11fb06.png"], ["Jade", 30426, "668e2a0082807.png"], ["Jiaoqiu", 30950, "66aa7b8619a3c.png"], ["Jing Yuan", 22814, "668e187f3a536.png"], ["Jingliu", 25644, "668e189d000d7.png"], ["Kafka", 23980, "668e191109af3.png"], ["Lingsha", 32257, "66fa98c3776e0.png"], ["Luka", 23981, "668e19d6b9907.png"], ["Luocha", 23975, "668e1a8162c1b.png"], ["Lynx", 23982, "668e1a9d46144.png"], ["March 7th", 22815, "668e1c77637b5.png"], ["Misha", 27628, "668e1c8b1e2c0.png"], ["Mortenax Blade", 45142, "69eb85275351c.png"], ["Moze", 31826, "66e13069c1f79.png"], ["Mydei", 35992, "68be3326936c6.png"], ["Natasha", 22816, "668e1ca4a99c4.png"], ["Pearl", 49578, "6abab0b8e3689.png"], ["Pela", 22817, "668e1cbac4390.png"], ["Phainon", 37300, "6844829bf29a2.png"], ["Qingque", 22818, "668e1ccf1c0d0.png"], ["Rappa", 32734, "671abad4a07ec.png"], ["Rin Tohsaka", 48602, "6a8c576ab2a15.png"], ["Robin", 29217, "668e1d3ce8461.png"], ["Robin Summeretto", 48658, "6a8f660761a7a.png"], ["Ruan Mei", 26948, "668e1d586371d.png"], ["Saber", 38054, "69a9e14601645.png"], ["Sampo", 22819, "668e1dfc1b25d.png"], ["Seele", 22820, "668e1e0d70d6e.png"], ["Serval", 22821, "668e1ef4b24fb.png"], ["Silver Wolf", 23973, "668e1f1385b01.png"], ["Silver Wolf Lv.999", 45143, "69eb87c77a43e.png"], ["Sparkle", 27701, "668e1f33d595c.png"], ["Sparxie", 44428, "69c5ae8f58c6a.png"], ["Stelle", 22826, "668e219dbfc1f.png"], ["Sunday", 33639, "678732260543a.png"], ["Sushang", 22822, "668e223f11c4a.png"], ["The Dahlia", 43310, "6a5e7813b6b2e.png"], ["The Herta", 34587, "67872f2dbbadb.png"], ["Tingyun", 22823, "668e280d6833d.png"], ["Topaz", 25643, "668e283ab2ff4.png"], ["Tribbie", 35560, "67ca8372b0c35.png"], ["Welt", 22827, "668e284f208f6.png"], ["Xueyi", 26950, "668e288d3eccf.png"], ["Yanqing", 22828, "668e289dd9b4d.png"], ["Yao Guang", 43937, "69a9d2164a749.png"], ["Yukong", 23976, "668e28ad5ea44.png"], ["Yunli", 30951, "66aa7ba28e963.png"]];

const EF: Seed[] = [
  [653896, "cloth from stellarblade for Gilberta", "Gilberta", "linyoude", "530-90_6993c90bcc9fa.jpg", "0.2", 1771293010, 1771420765],
  [691126, "Detective Gilberta", "Gilberta", "Farewell in a Dream", "530-90_6a473d1400d4f.jpg", "1.3", 1783054056, 1792916214],
  [652445, "Gilberta Cyber clothing", "Gilberta", "gu_jun", "530-90_698c99d8afef8.jpg", "1.0", 1770821851, 1793850567],
  [652310, "Xaihi Toggles", "Xaihi", "lingshii", "530-90_698bb28c6e744.jpg", "3", 1770764576, 1774265071],
  [659256, "Dorothy: Hands of Destiny (Xaihi)", "Xaihi", "jussiemeow", "530-90_69b18449b4c1e.jpg", "3", 1773241737, 1773925001],
  [667352, "Rossi Cocoa Pufflet", "Rossi", "AzNxde", "530-90_69d503ad04115.jpg", "3.5", 1775569440, 1784308183],
  [652215, "Perlica shorter dress", "Perlica", "ENDcloud", "530-90_698b988b36564.jpg", "2.7", 1770732728, 1774609470],
  [653922, "Phoebe Perlica", "Perlica", "tokoaee", "530-90_6993f336e7da5.jpg", "", 1771303841, 1771303841],
  [658554, "Surtr - I.T Collab Skin (Laevatein)", "Laevatain", "jussiemeow", "530-90_69adb4e102978.jpg", "", 1772992073, 1773561817],
  [653188, "Battlesuit Laevatain (toggles added)", "Laevatain", "Solly_", "530-90_6990844f34b8b.jpg", "1.2", 1771079137, 1789205009],
  [657792, "Yvonne Fashion Clothing", "Yvonne", "gu_jun", "530-90_69a9897d00450.jpg", "1.2.2", 1772719230, 1784354414],
  [653023, "Endmin in Casualwear", "Endministrator (F)", "Parrley", "530-90_698faaea573a5.jpg", "", 1771023757, 1771070371],
];

const EF_CHARS: CharSeed[] = [["Akekuri", 42721, "69764d6be2628.png"], ["Alesh", 42722, "69764d822061b.png"], ["Antal", 42723, "69764d98a8e72.png"], ["Arcane", 47395, "6a596c7724aee.png"], ["Arclight", 42724, "69764daa99724.png"], ["Ardelia", 42725, "69764dc241a90.png"], ["Argent Flow", 52119, "6b0dac22ae83d.png"], ["Avywenna", 42726, "69764dd4f1360.png"], ["Camille", 46924, "6a40786b7e1ee.png"], ["Catcher", 42727, "69764de5ad7b1.png"], ["Chen Qianyu", 42728, "69764dfc9a6da.png"], ["Da Pan", 42729, "69764e189932c.png"], ["Ember", 42730, "69764e26ea82a.png"], ["Endministrator (F)", 42719, "69764bdf57dc5.png"], ["Endministrator (M)", 42720, "69764bf9c2662.png"], ["Estella", 42731, "69764e4bcbccd.png"], ["Fluorite", 42732, "69764e96dd664.png"], ["Gilberta", 42733, "69764efb8e3f0.png"], ["Kay", 51898, "6b06d3414d406.jpg"], ["Laevatain", 42734, "69764f33c8f1e.png"], ["Last Rite", 42735, "69764f49e38c4.png"], ["Lifeng", 42736, "69764f62b3659.png"], ["Liino", 48075, "6a78f835ef5a9.png"], ["Mi Fu", 46272, "6a2311b391a77.png"], ["Mimino", 52120, "6b0dacc4da9ba.png"], ["Perlica", 42737, "69764f6ea5314.png"], ["Pogranichnik", 42738, "69764f8e91c10.png"], ["Purrchena", 50304, "6ad0f9a6a4fae.png"], ["Rossi", 44510, "69c950b63d61b.png"], ["Si", 50297, "6ad0f9bf8efc9.png"], ["Snowshine", 42739, "69764f9ed9859.png"], ["Tangtang", 44247, "69b9f10da3acf.png"], ["Typhoeus", 48868, "6a9874937856e.png"], ["Wulfgard", 42740, "69764fb871f2e.png"], ["Xaihi", 42741, "69764fcb30ee3.png"], ["Yvonne", 42742, "69764fd7807a7.png"], ["Zhuang Fangyi", 44984, "69e24a5227569.png"]];

const HI3: Seed[] = [
  [576788, "Badum! Kianya", "Kiana Kaslana", "Astutes", "530-90_67b7314d25894.jpg", "", 1740059158, 1740059158],
  [576772, "Badum! kiana with HoFi skintone", "Kiana Kaslana", "Astutes", "530-90_67b707b4bb470.jpg", "1.0", 1740048409, 1740048409],
  [628928, "Cat Eared Elysia - Hi Love Elf", "Elysia", "RainEndings", "530-90_68fab589b2883.jpg", "1.1", 1761261092, 1761492738],
  [519062, "Kallen Nun Outfit", "Kallen Kaslana", "FilSouza", "530-90_6663e9ee8de2f.jpg", "1.0", 1717824108, 1717824108],
  [566514, "Bride Herrscher of Sentience", "Fu Hua", "Melancolia", "530-90_6776f6d93f223.jpg", "", 1735850161, 1737401034],
  [573902, "Mei with Horns & Ahoge (+ Dorm chibi)", "Raiden Mei", "Astutes", "530-90_67a6985adc3b1.jpg", "", 1738971361, 1738971361],
  [502420, "HoO with Horns!", "Raiden Mei", "Astutes", "65fde85a5f7e7.jpg", "", 1711138939, 1711139529],
  [518904, "Rita AKA(Maid of celestia) W/Samir Outfit", "Rita Rossweisse", "Melancolia", "530-90_66633148079da.jpg", "", 1717774999, 1717843806],
  [543004, "Himeko x Mavuika", "Murata Himeko", "Melancolia", "530-90_66eaffd06385e.jpg", "", 1726676974, 1726676974],
  [502940, "Senadina - Elysia Retexture", "Senadina", "Kur0balls", "530-90_66016b13cf729.jpg", "v1.1.0", 1711419924, 1711420017],
];

const HI3_CHARS: CharSeed[] = [["\"Lantern\"", 45469, "69fb8bfd910f5.png"], ["Ai Hyperion Λ", 28543, "69fb7b430a3fb.png"], ["Aponia", 28539, "69fb7ec26578e.png"], ["Asuka", 28534, "69fb78a579506.png"], ["Bronya Zaychik", 23624, "69fb74fed7633.png"], ["Carole Pepper", 28537, "69fb7b3289d5f.png"], ["Coralie 6626 Planck", 28447, "69fb7b2c76965.png"], ["Dreamseeker", 49788, "6ac00d44ac491.png"], ["Durandal", 23636, "69fb78af3e5e5.png"], ["Eden", 23635, "69fb7afba8b10.png"], ["Elysia", 23629, "69fb78b456e63.png"], ["Erdős Helia", 28448, "69fb7eafb5a83.png"], ["Fischl", 28449, "69fb78bb15a54.png"], ["Fu Hua", 23627, "69fb77adb8e60.png"], ["Griseo", 28540, "69fb7af16316b.png"], ["Kallen Kaslana", 28551, "69fb77b52cd1c.png"], ["Kiana Kaslana", 23622, "69fb70529f8d9.png"], ["Li Sushang", 28542, "69fb7ac8455b7.png"], ["Liliya Olenyeva", 28530, "69fb78cde7493.png"], ["Misteln Schariac", 28546, "69fb7ab6b3bab.png"], ["Mobius", 28536, "69fb7ab1f2398.png"], ["Murata Himeko", 23625, "69fb772dae7a3.png"], ["Natasha Cioara", 28535, "69fb7a9f3b0dc.png"], ["Pardofelis", 28538, "69fb7a99567e6.png"], ["PROMETHEUS", 28545, "69fb7a93f2aa4.png"], ["Raiden Mei", 23623, "69fb7506bec92.png"], ["Rita Rossweisse", 28450, "69fb77c3e7569.png"], ["Rozaliya Olenyeva", 28533, "69fb78c935ac0.png"], ["Seele Vollerei", 28451, "69fb77bedef24.png"], ["Senadina", 28446, "69fb7a5d442c4.png"], ["Shigure Kira", 28547, "69fb7a582ae4d.png"], ["Sirin", 28548, "69fb7a478d9b4.png"], ["Songque", 45470, "69fb8c0702781.png"], ["Sparkle", 38632, "69fb7a390a517.png"], ["Susannah Manatt", 28544, "69fb7a4d5b65c.png"], ["Thelema Nutriscu", 45468, "69fb7f552b1d5.png"], ["Theresa Apocalypse", 23626, "69fb76fe22ba1.png"], ["Vill-V", 28541, "69fb7a293c7d5.png"], ["Vita", 45471, "69fb8c15e8f53.png"], ["Yae Sakura", 28550, "69fb77286d07a.png"]];

// Silver Palace (fetched 2026-12-23, mods without a content rating)
const SP: Seed[] = [
  [761932, "Ashley (New Assistant) - Cinematic Police Outfit", "Cinderella", "appulen", "530-90_6b2babcdbe83f.jpg", "1.1", 1798024321, 1798037322],
  [760201, "Gothic Cinderella", "Cinderella", "gammersnl1", "530-90_6b27e581a34fe.jpg", "V1.21", 1797777314, 1797863868],
  [761234, "Flower girl Feys", "Feys", "balticag", "530-90_6b2a1bba3ebe2.jpg", "", 1797922049, 1797924301],
  [762048, "Officer Firtho", "Firtho", "balticag", "6b2becc60fe7b.jpg", "", 1798040847, 1798040847],
  [759277, "Munin Café Knit", "Munin", "DesirexX", "530-90_6b2bcac897c5f.jpg", "0.4.5-rc19-s2", 1797633573, 1798032556],
  [760919, "Detective Vertin - Munin skin", "Munin", "Imax1337", "530-90_6b2971d234feb.jpg", "", 1797878594, 1797878594],
  [759927, "Santa Girl Munin", "Munin", "S1mple5578", "530-90_6b272c1f502b7.jpg", "", 1797729385, 1797729385],
  [761882, "Blue Rex", "Rex", "rhenoa24_", "530-90_6b2b803c7e872.jpg", "", 1798014758, 1798023265],
  [761889, "Secret Character?! Maid Tachi", "Susan", "balticag", "530-90_6b2b8c059b019.jpg", "v2", 1798016244, 1798076834],
  [758921, "Casual Tinsley without coat", "Tinsley", "balticag", "530-90_6b24be2330e5b.jpg", "", 1797570146, 1797570146],
  [761715, "Zephyr Mount - Royal Damask", "", "Kinyco", "530-90_6b2b274fa53a7.jpg", "1.0", 1797990680, 1797990680],
  [761368, "ClarityFix", "", "RanMewo", "530-90_6b2a881b6e641.jpg", "1.0", 1797949511, 1798002564],
  [757630, "Hide UID", "", "Daturas", "530-90_6b21878b0f345.jpg", "v1.0", 1797359585, 1797370865],
  [758141, "HUD Control", "", "Daturas", "530-90_6b23066b22c70.jpg", "v1.0", 1797458401, 1797458401],
];

const SP_CHARS: CharSeed[] = [["Alf", 52708, "6b205c56c8bbd.png"], ["Argos", 52709, "6b205c7c69f43.png"], ["Bentham", 52710, "6b205c82a8b25.png"], ["Captain Kaboom", 52711, "6b205c8d17d71.png"], ["Cinderella", 52712, "6b205c9587a0a.png"], ["Cordelia", 52713, "6b205c9d49fae.png"], ["Cynthia II", 52714, "6b205ca4ca959.png"], ["Feys", 52715, "6b205cad3676d.png"], ["Firtho", 52716, "6b205cb385c27.png"], ["Gratia", 52717, "6b205cbcacf5f.png"], ["Grimm", 52718, "6b205cc3c24bc.png"], ["Gucia", 52719, "6b205cca45bf7.png"], ["Hugin", 52720, "6b205ccff10cd.png"], ["Lorin", 52721, "6b205cd8920c1.png"], ["Morgane", 52722, "6b205cdf221b6.png"], ["Munin", 52723, "6b205ce7a94cb.png"], ["Red Rose", 52724, "6b205ceddcc98.png"], ["Rex", 52725, "6b205cf4ddb93.png"], ["Skink", 52726, "6b205cfb0a843.png"], ["Susan", 52727, "6b205d00b8b20.png"], ["Tinsley", 52728, "6b205d07137d9.png"]];

// Neverness to Everness (fetched 2026-12-24, mods without a content rating)
const NTE: Seed[] = [
  [739584, "Elyms: The Luxe Collection", "Elyms", "Mae & Zoe", "530-90_6af681d2c355e.jpg", "1.3", 1794495203, 1794617542],
  [677849, "Rossi Over Nanally", "Nanally", "mephy-kuns", "530-90_6a8bd85cde23a.jpg", "1.4", 1778985967, 1794335661],
  [692239, "Daffodill - Long Hair", "Daffodill", "hawatari", "530-90_6a4c64ccde30e.jpg", "1.02", 1783391712, 1783762289],
  [681278, "Witch Klee Outfit For Sakiri", "Sakiri", "mephy-kuns", "530-90_6a19067860742.jpg", "1.1", 1780025230, 1782592430],
  [676096, "Bailu Outfit For Sakiri", "Sakiri", "mephy-kuns", "530-90_69fffe0358316.jpg", "1.1", 1778385400, 1782592678],
  [685158, "Satoru Gojo as Baicang", "Baicang", "Nemix3D", "530-90_6a2b19d8b7952.jpg", "", 1781209663, 1782021150],
  [732164, "Hatsune Miku", "Akane", "Nemix3D", "530-90_6ade2b1bb77d1.jpg", "", 1792945044, 1792945044],
  [685300, "Aria As Haniel", "Haniel", "MizukiForFun", "530-90_6a2bceace6d78.jpg", "1.0", 1781256707, 1781256789],
  [755658, "Blackbird Claude", "Blackbird", "Echo4", "530-90_6b1d58b065442.jpg", "1.2", 1797086733, 1797960338],
  [750647, "Lacrimosa Winter Coat", "Lacrimosa", "mgRi1", "530-90_6b127f1863ece.jpg", "", 1796374399, 1796573151],
  [684102, "Dialyn as Lacrimosa", "Lacrimosa", "Sonicarrito", "530-90_6a25bdc8bba89.jpg", "", 1780858453, 1780858453],
  [719321, "ZZZ LinKoFC!", "Linko", "KKT@banana", "530-90_6ab0955f8f6c6.jpg", "3.0", 1789958302, 1790481363],
  [695368, "Porsche Outfit Mod", "Zero (M)", "Nemix3D", "530-90_6a5ba82f7e7cf.jpg", "1.1", 1784391840, 1793542636],
  [682397, "Mint Police", "Mint", "Leonaura", "530-90_6a1de8a026a2b.jpg", "", 1780345152, 1780345152],
  [735448, "PORSCHE 911 GT3RS MANTHEY", "", "horiktia77", "530-90_6ae848f7804a2.jpg", "version FIX", 1793608689, 1795010565],
  [687435, "Cooldown Timers", "", "rzwei", "530-90_6a364ee513df6.jpg", "1.2.7", 1781944934, 1787140847],
  [676111, "Debloated HUD", "", "RokkuDayo", "530-90_6a00167c39328.jpg", "", 1778391036, 1783791036],
];

const NTE_CHARS: CharSeed[] = [["Adler", 43034, "6a308713b7c34.png"], ["Akane", 49661, "6abdaf0e1317c.png"], ["Aurelia", 46387, "6a2735bbd8423.png"], ["Baicang", 43035, "6a308720b6ee0.png"], ["Blackbird", 49659, "6abdada975cf4.png"], ["Chaos", 46559, "6a30893ae35fc.png"], ["Chiz", 45472, "69fb8f011ef27.png"], ["Daffodill", 45474, "69fb8f16e41b3.png"], ["Edgar", 45475, "69fb8f1eebe18.png"], ["Ellie", 52819, "6b2426ccca476.png"], ["Elyms", 51360, "6af4dad8e75db.png"], ["Exe", 51362, "6af4dbbaa0fa0.png"], ["Fadia", 43036, "6a3087866ad5b.png"], ["Haniel", 45473, "69fb8f0e33464.png"], ["Hathor", 43037, "6a30878d38572.png"], ["Hotori", 43038, "6a3087959c784.png"], ["Iroi", 46560, "6a308943885f1.png"], ["Jiuyuan", 45476, "69fb8f28d5608.png"], ["Lacrimosa", 43039, "6a3087a84039d.png"], ["Linko", 48013, "6a7653612e238.png"], ["Mint", 43040, "6a3087ae81887.png"], ["Nanally", 43041, "6a3087c201ba3.png"], ["Nitsa", 52818, "6b242659f136a.png"], ["Sakiri", 43042, "6a308804cca2a.png"], ["Shinku", 46561, "6a30894ea853d.png"], ["Sinclair", 52817, "6b2425e2ccf9b.png"], ["Skia", 43043, "6a30880be0777.png"], ["Zankou", 48011, "6a7652f44138e.png"], ["Zero (F)", 43032, "6a308817e5c41.png"], ["Zero (M)", 43033, "6a30881ed1ad5.png"]];

// per game: which seeds start off, which have an update waiting, which conflict, which are nsfw, which have keys
const OFF: Record<string, number[]> = {
  zzz: [574394, 568002, 599335, 601544, 565171, 543851, 687961, 544174, 605681, 609502, 571459, 576030, 568855, 547826],
  gi: [478481, 491724, 499718, 509289, 449990, 476410],
  ww: [530696, 555933, 589147, 567381],
  hsr: [548670, 505181, 562299], ef: [691126, 659256, 653922, 653188], hi3: [576772, 502420],
  sp: [760201, 759277, 759927], nte: [676096, 684102],
};
// these keep an older copy (installed before their last GameBanana update), so the real update check finds them
const UPDATES = [558182, 583065, 534637, 420426, 573664];
const CONFLICTS = [534637, 540496];
const NSFW = [578089];
const FAVOURITES = [537300, 563440, 482033];
// removed before the demo starts: [GameBanana mod id, days ago, where it is now]
const REMOVED: Record<string, Array<[number, number, "trash" | "archive"]>> = {
  zzz: [[599335, 3, "trash"], [571459, 40, "archive"]],
  gi: [[476410, 9, "trash"]],
  ww: [[567381, 26, "archive"]],
};

const tidy = (s: string) => s.replace(/[<>:"/\\|?*]/g, "").trim();
const hexId = (n: number) => n.toString(16).padStart(32, "0");
const stripOff = (folder: string) => folder.replace(/^disabled[\s_-]*/i, "");

// the outfit each mod needs: the user's pick from the mod's menu wins, else the mod's name (the real app reads the
// mod's ini hashes first, see crates/gacha-core/src/outfits.rs)
const outfitPicks = new Map<string, string>();
function demoOutfit(game: string, m: ModEntry) {
  const list = outfitsOf(game, m.character);
  const pick = outfitPicks.get(m.id);
  if (pick && (pick === USUAL_LOOK || list.some((o) => o.id === pick))) {
    m.outfit = pick === USUAL_LOOK ? null : pick;
    m.outfitSet = true;
    return;
  }
  m.outfit = list.length ? outfitFromNames(list, [m.name, m.folder])?.id ?? null : null;
  m.outfitSet = false;
}

function seedMods(game: string, seeds: Seed[]): ModEntry[] {
  const modsDir = demoDb.games.find((g) => g.id === game)?.modsDir ?? "C:\\Users\\Player\\Mods";
  return seeds.map(([gbId, name, character, submitter, file, version, added, updated], i) => {
    const on = !OFF[game]?.includes(gbId);
    const folder = `${on ? "" : "DISABLED "}${tidy(name)}`;
    const group = tidy(character);
    return {
      id: hexId(gbId), game, name, folder, relPath: `${group}/${folder}`, path: `${modsDir}\\${group}\\${folder}`, enabled: on, character, group,
      source: { site: "gamebanana", modId: gbId, fileId: null, url: `https://gamebanana.com/mods/${gbId}`, submitter, fileName: null, remoteUpdated: UPDATES.includes(gbId) ? added : updated },
      version: version || null,
      // installed some days after the mod appeared, newest first in the list
      installedAt: Math.min(demoNow() - i * 86400 * 3, (UPDATES.includes(gbId) ? added : Math.max(added, updated)) + 86400 * 2),
      sizeBytes: Math.round((14 + ((gbId * 7) % 90)) * 1024 * 1024 * (1 + (gbId % 3) / 4)),
      fileCount: 9 + (gbId % 31), iniCount: 1 + (gbId % 3 === 0 ? 1 : 0), preview: SS + file,
      tags: gbId % 4 === 0 ? ["outfit"] : [], notes: null, favorite: FAVOURITES.includes(gbId), nsfw: NSFW.includes(gbId),
      hasKeys: game !== "sp" && game !== "nte" && gbId % 2 === 0, conflicts: CONFLICTS.includes(gbId) ? 1 : 0, updateAvailable: UPDATES.includes(gbId),
    };
  });
}

// mods without a character, put in by hand (no GameBanana page): [name, group folder or null for the top level]
const ZZZ_LOOSE: Array<[string, string | null]> = [
  ["RabbitFX", null], ["ORFix", null], ["Cleaner HUD", "UI"], ["Bigger subtitles", "UI"], ["Eous plushie", "OtherMisc"],
];

function looseMods(game: string, list: Array<[string, string | null]>): ModEntry[] {
  const modsDir = demoDb.games.find((g) => g.id === game)?.modsDir ?? "C:\\Users\\Player\\Mods";
  return list.map(([name, group], i) => ({
    id: hexId(900000 + i), game, name, folder: name, relPath: group ? `${group}/${name}` : name, path: `${modsDir}\\${group ? `${group}\\` : ""}${name}`,
    enabled: i < 3, character: null, group, source: null, version: null, installedAt: demoNow() - (i + 2) * 86400 * 5,
    sizeBytes: (40 + i * 170) * 1024, fileCount: 2 + i, iniCount: 1, preview: null, tags: [], notes: null, favorite: false, nsfw: false,
    hasKeys: false, conflicts: 0, updateAvailable: false,
  }));
}

// mods for one piece of a character, put in by hand, off at the start: a bottom or a hair mod goes on next to an
// outfit (demoClash). [name, character]
const ZZZ_PIECES: Array<[string, string]> = [["H Redux (Bottom)", "Ellen Joe"], ["Ellen pink hair", "Ellen Joe"]];

function pieceMods(game: string, list: Array<[string, string]>): ModEntry[] {
  return looseMods(game, list.map(([name, who]) => [name, tidy(who)])).map((m, i) => {
    const folder = `DISABLED ${m.name}`;
    return { ...m, id: hexId(910000 + i), character: list[i]![1], enabled: false, folder, relPath: `${m.group}/${folder}`, path: m.path.replace(/[^\\]+$/, folder) };
  });
}

// `?placed`: one of each kind that goes somewhere else than Mods (gacha-core placed.rs). [name, group, where]
const PLACED: Array<[string, string, NonNullable<ModEntry["goes"]>]> = [
  ["Quiet Battle Theme", "OtherMisc", "sounds"], ["Warm Evening", "OtherMisc", "reshade"], ["Far View", "OtherMisc", "settings"], ["Gold Cursor", "UI", "files"], ["Winter Coat", "OtherMisc", "eff"],
];
const placedMods = (game: string): ModEntry[] => (!placedScene || game === "sp" || game === "nte" ? [] : looseMods(game, PLACED.map(([name, group]) => [name, group]))
  .map((m, i) => ({ ...m, id: hexId(920000 + i), goes: PLACED[i]![2], iniCount: 0, enabled: i !== 3 })));

const chars = (list: CharSeed[]): Character[] =>
  list.map(([name, id, icon]) => ({ name, gbCategoryId: id, icon: ICO + icon, modCount: 0, enabledCount: 0 }));

// `?big` (or `?big=N`): every seeded game gets N mods (1200 by default), for timing the screens with a big library
// (work/build/startup/measure.mjs). The extra mods copy the seeds' pictures and links, spread over every character,
// and start off.
const BIG_LOOKS = ["Summer", "Maid", "Casual", "Swimsuit", "Gothic", "Office", "Idol", "Winter", "Retexture", "Recolour", "Nurse", "Witch"];
function bigLibrary(list: ModEntry[], cast: CharSeed[]): ModEntry[] {
  const asked = typeof location === "undefined" ? null : new URLSearchParams(location.search).get("big");
  if (asked === null) return list;
  const want = Number(asked) || 1200;
  const seeds = list.filter((m) => m.source);
  if (!seeds.length) return list;
  const out = [...list];
  for (let k = out.length; k < want; k++) {
    const s = seeds[k % seeds.length]!;
    const who = cast[k % cast.length]![0];
    const name = `${BIG_LOOKS[k % BIG_LOOKS.length]} ${who} ${Math.floor(k / BIG_LOOKS.length)}`;
    const folder = `DISABLED ${tidy(name)}`, group = tidy(who);
    out.push({ ...s, id: hexId(0x7000000 + k), name, folder, character: who, group, relPath: `${group}/${folder}`,
      path: s.path.replace(/[^\\]+\\[^\\]+$/, `${group}\\${folder}`), enabled: false, favorite: false, updateAvailable: false, conflicts: 0,
      installedAt: s.installedAt - k * 3600, tags: [] });
  }
  return out;
}

// profile rows: profile id -> mod id -> on
const members = new Map<number, Map<string, boolean>>();
/** A profile snapshot with its place in the game's list, like the backend's. */
type Snapshot = ProfileSnapshot & { sort?: number | null };
let nextProfile = 1;
/** Deleted profiles that can be restored (backend: profiles.rs, "Deleted"). */
const deletedProfiles: Array<{ id: number; at: number; snap: Snapshot }> = [];
const DELETED_DAYS = 30;
let nextTrash = 1;
const trash: Array<TrashEntry & { mod: ModEntry }> = [];
/** The preview a mod had before the user set their own (mod id to preview). */
const keptPreview = new Map<string, string | null>();

const err = (message: string, kind = "invalid") => ({ kind, message });
const mods = (game: string) => demoDb.mods.get(game) ?? [];
const setMods = (game: string, list: ModEntry[]) => demoDb.mods.set(game, list);
const findMod = (game: string, id: string) => {
  const m = mods(game).find((x) => x.id === id);
  if (!m) throw err("That mod isn't in the library anymore. Rescan to refresh the list");
  return m;
};

/** Parts of demo mods: an "Operation Yum" mod came with its icons in the same archive. */
const demoParts = new Map<string, ModPart[]>();
/** Give a demo mod parts (an install of several folders from one archive). */
export function demoSetParts(id: string, names: string[]) {
  demoParts.set(id, names.map((name, i) => ({ folder: name, name, enabled: true, iniCount: i + 1, sizeBytes: (18 + i * 7) * 1024 * 1024 })));
}
function partsOf(m: ModEntry): ModPart[] {
  let list = demoParts.get(m.id);
  if (!list) {
    const names = /operation yum/i.test(m.name) ? [m.name, "1 Icon Portrait", "2 Icon Big", "3 Icon Small"] : [];
    list = names.map((name, i) => ({ folder: name, name, enabled: true, iniCount: i === 0 ? 3 : 1, sizeBytes: i === 0 ? 129_000_000 : 180_000 + i * 40_000 }));
    demoParts.set(m.id, list);
  }
  return list;
}

const withParts = (m: ModEntry): ModEntry => ({ ...m, parts: partsOf(m).length });

function stamp(p: Profile): Profile {
  const rows = members.get(p.id);
  const ids = new Set(mods(p.game).map((m) => m.id));
  const count = rows ? [...rows].filter(([id, on]) => on && ids.has(id)).length : 0;
  return { ...p, modCount: count };
}

function capture(p: Profile) {
  members.set(p.id, new Map(mods(p.game).map((m) => [m.id, m.enabled])));
  p.updatedAt = demoNow();
}

function newProfile(game: string, name: string, extra: Partial<Profile> = {}): Profile {
  const t = demoNow();
  return { id: nextProfile++, game, name, icon: null, color: null, banner: null, description: null, active: false, modCount: 0, createdAt: t, updatedAt: t, hotkey: null, hidden: false, ...extra };
}

function freeName(game: string, name: string, except?: number) {
  const base = name.trim() || "Profile";
  const taken = (n: string) => (demoDb.profiles.get(game) ?? []).some((p) => p.id !== except && p.name.toLowerCase() === n.toLowerCase());
  let cand = base;
  for (let n = 2; taken(cand); n++) cand = `${base} (${n})`;
  return cand;
}

/** Profiles made from another manager's presets, and gone again with Undo. */
export function demoPresets(game: string, names: string[]): number[] {
  const made = names.map((n) => newProfile(game, freeName(game, n)));
  profilesOf(game).push(...made);
  return made.map((p) => p.id);
}
export const demoNoPresets = (game: string, ids: number[]) => { demoDb.profiles.set(game, profilesOf(game).filter((p) => !ids.includes(p.id))); };

function profilesOf(game: string): Profile[] {
  let list = demoDb.profiles.get(game);
  if (!list || !list.length) {
    const d = newProfile(game, "Default", { active: true });
    capture(d);
    list = [d];
    demoDb.profiles.set(game, list);
  }
  return list;
}

function snapshotOf(p: Profile): Snapshot {
  return { profile: stamp(p), mods: [...(members.get(p.id) ?? [])].map(([modId, enabled]) => ({ modId, enabled })), vars: [], sort: profilesOf(p.game).indexOf(p) };
}

/** A profile back as one not in use; switching to it puts its mods back. */
function restoreProfile(snap: Snapshot): Profile {
  const s = snap.profile;
  const list = profilesOf(s.game);
  const taken = [...demoDb.profiles.values()].flat().some((x) => x.id === s.id);
  const id = !taken && s.id > 0 ? s.id : nextProfile++;
  nextProfile = Math.max(nextProfile, id + 1);
  const p: Profile = { ...s, id, name: freeName(s.game, s.name), active: false, modCount: 0 };
  members.set(id, new Map(snap.mods.map((m) => [m.modId, m.enabled])));
  // back in its place in the list
  list.splice(typeof snap.sort === "number" ? Math.min(snap.sort, list.length) : list.length, 0, p);
  return stamp(p);
}

/** A game's deleted profiles, without the ones Undo brought back. */
const goneOf = (game: string) => deletedProfiles.filter((d) => d.snap.profile.game === game && !profilesOf(game).some((p) => p.id === d.snap.profile.id) && d.at > demoNow() - DELETED_DAYS * 86400);

function findProfile(id: number): Profile {
  for (const list of demoDb.profiles.values()) {
    const p = list.find((x) => x.id === id);
    if (p) return p;
  }
  throw err("That profile isn't there anymore");
}

function onChange(game: string, change: ModChange) {
  const active = (demoDb.profiles.get(game) ?? []).find((p) => p.active);
  if (!active || !change.changed.length) return;
  const rows = members.get(active.id) ?? new Map<string, boolean>();
  const before = new Map(rows);
  for (const m of change.changed) rows.set(m.id, m.enabled);
  members.set(active.id, rows);
  active.updatedAt = demoNow();
  keepVersion(active, "live", before);
}

// earlier versions of each profile, newest first (backend: profiles.rs, "Versions")
type DemoVersion = { id: number; at: number; why: ProfileVersion["why"]; rows: Map<string, boolean> };
const versionsOf = new Map<number, DemoVersion[]>();
let nextVersion = 1;
const onIds = (rows: Map<string, boolean> | undefined) => new Set([...(rows ?? [])].filter(([, on]) => on).map(([id]) => id));

/** Keep `before` as a version of `p` when the mods it has on changed; small changes within ten minutes join. */
function keepVersion(p: Profile, why: "live" | "edit" | "switch" | "capture" | "restore", before: Map<string, boolean>) {
  const a = onIds(before), b = onIds(members.get(p.id));
  const moved = [...a].filter((x) => !b.has(x)).length + [...b].filter((x) => !a.has(x)).length;
  if (!moved) return;
  const small = (why === "live" || why === "edit") && moved <= 2;
  const kind: ProfileVersion["why"] = small ? "toggle" : why === "live" || why === "edit" ? "mods" : why;
  const list = versionsOf.get(p.id) ?? [];
  if (small && list[0]?.why === "toggle" && demoNow() - list[0].at < 600) return;
  list.unshift({ id: nextVersion++, at: demoNow(), why: kind, rows: new Map(before) });
  versionsOf.set(p.id, list.slice(0, 20));
}

/** Rename one mod like the backend does; false when it already was in that state. */
function toggle(game: string, m: ModEntry, on: boolean): boolean {
  if ((m.enabled || !!m.standby) === on) return false;
  const base = stripOff(m.folder) || "Mod";
  const siblings = new Set(mods(game).filter((x) => x.group === m.group && x.id !== m.id).map((x) => x.folder.toLowerCase()));
  const want = on ? base : `DISABLED ${base}`;
  let folder = want;
  for (let n = 2; siblings.has(folder.toLowerCase()); n++) folder = `${want} (${n})`;
  const parentPath = m.path.slice(0, m.path.length - m.folder.length);
  m.folder = folder;
  m.relPath = m.group ? `${m.group}/${folder}` : folder;
  m.path = parentPath + folder;
  m.enabled = on;
  m.standby = false;
  if (!on) m.conflicts = 0;
  codeSwitched(game, m);
  return true;
}

/** Live switching (demo/ingame.ts) plugs in here, like live.rs does in the backend's library. */
export const liveHooks: {
  /** Ids of the live skins among these. */
  live?: (game: string) => Set<string>;
  /** Switch live skins: on picks one, off picks none when it's showing. */
  switch?: (game: string, targets: Array<[string, boolean]>) => ModChange;
  /** A skin that isn't live came on: the character's live skins show none. */
  hide?: (game: string, character: string) => ModChange | null;
  /** These live skins stop switching and stay loaded as plain mods. The ids taken out. */
  release?: (game: string, ids: string[]) => string[];
  /** Each live mod's group and slot. */
  places?: (game: string) => Map<string, [number, number]>;
  /** These mods switch in game again, in the places they had. */
  putIn?: (game: string, places: Map<string, [number, number]>) => void;
  /** Whether every character switches in game, and setting that alone. */
  all?: (game: string) => boolean;
  setAll?: (game: string, on: boolean) => void;
} = {};

// ── Undo and Redo of what turned mods on or off (backend library/states.rs) ──

function statesNow(game: string): Map<string, ModState> {
  const places = liveHooks.places?.(game);
  return new Map(mods(game).map((m) => [m.id, { id: m.id, name: m.name, on: m.enabled, standby: !!m.standby, offWithParent: offWithParent.has(m.id), live: places?.get(m.id) ?? [0, 0] }]));
}

/** Run a change and note how each mod it touched was before and after. */
export async function noted<T extends { states?: StateChange }>(game: string, change: () => Promise<T> | T): Promise<T> {
  const before = statesNow(game), all = liveHooks.all?.(game);
  const out = await change();
  gameHooks.changed?.(game);
  const after = statesNow(game), allNow = liveHooks.all?.(game);
  const was: ModStates = { mods: [] }, now: ModStates = { mods: [] };
  if (all !== allNow) { was.liveAll = all; now.liveAll = allNow; }
  for (const [id, a] of before) {
    const b = after.get(id);
    if (!b) { was.mods.push({ ...a, live: a.live![1] ? a.live : undefined }); continue; }
    const same = String(a.live) === String(b.live);
    if (same && a.on === b.on && a.standby === b.standby && a.offWithParent === b.offWithParent) continue;
    was.mods.push({ ...a, live: same ? undefined : a.live });
    now.mods.push({ ...b, name: a.name, live: same ? undefined : b.live });
  }
  return was.mods.length || was.liveAll !== undefined ? { ...out, states: { was, now } } : out;
}

/** These mods go back to exactly that, and no other mod changes. */
function putBack(game: string, states: ModStates): ModChange {
  const here = states.mods.filter((s) => mods(game).some((m) => m.id === s.id));
  const gone = states.mods.filter((s) => !here.includes(s)).map((s) => s.name);
  const missing = !gone.length ? [] : [gone.length === 1 ? `${gone[0]} isn't in the Mods folder any more` : `${gone.slice(0, -1).join(", ")} and ${gone.at(-1)} aren't in the Mods folder any more`];
  if (gone.length && !here.length) throw err(missing[0]!, "gone");
  if (states.liveAll !== undefined) liveHooks.setAll?.(game, states.liveAll);
  const places = liveHooks.places?.(game);
  liveHooks.release?.(game, here.filter((s) => s.live && !s.live[1] && places?.has(s.id)).map((s) => s.id));
  liveHooks.putIn?.(game, new Map(here.flatMap((s) => (s.live?.[1] && !places?.has(s.id) ? [[s.id, s.live] as const] : []))));
  const change: ModChange = { changed: [], removed: [], notes: [] };
  for (const on of [false, true]) {
    const ids = here.filter((s) => s.on === on).map((s) => s.id);
    if (ids.length) change.notes.push(...setEnabled(game, ids, on, false).notes);
  }
  for (const s of here) if (s.offWithParent) offWithParent.add(s.id); else offWithParent.delete(s.id);
  change.changed = here.map((s) => ({ ...findMod(game, s.id) }));
  onChange(game, change);
  return { ...change, notes: [...change.notes, ...missing], recounted: [] };
}

/** Turn mods on or off. Live skins switch in game instead of being renamed (backend library::set_enabled). */
export function setEnabled(game: string, ids: string[], on: boolean, oneSkin: boolean): ModChange {
  const live = liveHooks.live?.(game) ?? new Set<string>();
  const picks = ids.filter((i) => live.has(i));
  if (!picks.length || !liveHooks.switch) return setFolders(game, ids, on, oneSkin);
  const rest = ids.filter((i) => !live.has(i));
  const change: ModChange = rest.length ? setFolders(game, rest, on, oneSkin) : { changed: [], removed: [], notes: [] };
  const sw = liveHooks.switch(game, picks.map((i) => [i, on]));
  if (oneSkin) {
    const shown = sw.changed.filter((e) => e.enabled && e.character && !e.parent);
    const offs = mods(game).filter((o) => (o.enabled || o.standby) && !live.has(o.id) && !ids.includes(o.id)
      && shown.some((s) => s.character!.toLowerCase() === o.character?.toLowerCase() && demoClash(s, o)));
    if (offs.length) {
      const off = setFolders(game, offs.map((o) => o.id), false, false);
      change.changed.push(...off.changed);
    }
  }
  onChange(game, sw);
  change.changed.push(...sw.changed);
  change.notes.push(...sw.notes);
  return change;
}

/** Rename folders only, live skins included. */
export function setFolders(game: string, ids: string[], on: boolean, oneSkin: boolean): ModChange {
  const list = mods(game);
  const byId = new Map(list.map((m) => [m.id, m]));
  if (ids.length && !ids.some((id) => byId.has(id))) throw err("Those mods aren't in the library anymore. Rescan to refresh the list");
  const change: ModChange = { changed: [], removed: [], notes: [] };
  const turnedOn: string[] = [];
  for (const id of new Set(ids)) {
    const m = byId.get(id);
    if (!m) continue;
    if (on) turnedOn.push(id);
    if (toggle(game, m, on)) change.changed.push({ ...m });
  }
  if (on && oneSkin) {
    for (const id of turnedOn) {
      const m = byId.get(id);
      // a sub-mod is an add-on, never another skin: it turns nothing off
      if (!m?.character || m.parent) continue;
      const hidden = pieceOf(m) ? null : liveHooks.hide?.(game, m.character);
      if (hidden) { change.changed.push(...hidden.changed); change.notes.push(...hidden.notes); }
      const live = liveHooks.live?.(game);
      for (const o of list) {
        if (o.id === id || ids.includes(o.id) || !o.enabled || live?.has(o.id) || o.character?.toLowerCase() !== m.character.toLowerCase() || !demoClash(m, o)) continue;
        if (toggle(game, o, false)) change.changed.push({ ...o });
      }
    }
  }
  onChange(game, change);
  return change;
}

const oneSkinOn = (game: string) => demoDb.settings.get(`${game}.oneSkin`) !== "0";
const rootOf = (m: ModEntry) => m.parent || m.id;
// the piece of the character a mod changes, from its name, or null for a whole outfit (the real app compares the
// hashes the mods' inis change: library.rs `clashes`)
const PIECE = /\b(hair|bottom|top|shoes|socks|stockings|weapon|gloves|hat|glasses|nails|makeup|tattoos?|recolou?r(?:ed)?)\b/i;
const pieceOf = (m: ModEntry) => m.name.match(PIECE)?.[1]?.toLowerCase().replace(/^recolou?r(ed)?$/, "recolour") ?? null;
/** Two mods change the same parts: two outfits, or two mods for one piece. Never within one family. */
const demoClash = (a: ModEntry, b: ModEntry) => rootOf(a) !== rootOf(b) && pieceOf(a) === pieceOf(b);
const sameSkin = (a: ModEntry, b: ModEntry) => !!a.character && a.character.toLowerCase() === b.character?.toLowerCase() && demoClash(a, b);
/** Of `others`, the ones that clash with any of `ids` (backend library::overlapping). A sub-mod clashes with nothing
 *  while its parent is on, else its parent counts. */
function demoOverlapping(game: string, ids: string[], others: string[]): string[] {
  const byId = new Map(mods(game).map((m) => [m.id, m]));
  const going = ids.flatMap((id) => {
    const m = byId.get(id);
    if (!m?.parent) return m ? [m] : [];
    const p = byId.get(m.parent);
    return p && !p.enabled && !ids.includes(p.id) ? [p] : [];
  });
  return others.filter((o) => { const x = byId.get(o); return !!x && going.some((g) => demoClash(g, x)); });
}

/** Live skins going on that have to show next to the skin their group shows (backend library::leave_groups): a
 *  sub-mod, one that doesn't clash with it, or every one with `keep` (Keep both, Shift). They stop switching. */
function leaveGroups(game: string, ids: string[], keep: boolean): string[] {
  const live = liveHooks.live?.(game);
  if (!live?.size || !liveHooks.release) return [];
  const list = mods(game);
  const leaving = ids.filter((id) => {
    const m = list.find((x) => x.id === id);
    if (!m || !live.has(id)) return false;
    if (m.parent) return true;
    const shown = list.find((o) => o.enabled && o.id !== id && live.has(o.id) && !!o.character && o.character.toLowerCase() === m.character?.toLowerCase());
    return !!shown && (keep || !demoClash(m, shown));
  });
  return leaving.length ? liveHooks.release(game, leaving) : [];
}

/** Sub-mods that were on when their parent went off (backend Sidecar::off_with_parent). */
const offWithParent = new Set<string>();

/** Sub-mods go with their parent (backend library::with_family): a sub-mod on brings its parent, a parent off takes
 *  its sub-mods, and on again brings back the ones that were on. */
function withFamily(game: string, ids: string[], on: boolean): { ids: string[]; notes: string[] } {
  const list = mods(game);
  const byId = new Map(list.map((m) => [m.id, m]));
  const out = [...ids];
  const notes: string[] = [];
  for (const id of ids) offWithParent.delete(id);
  if (on) {
    for (const id of ids) {
      const m = byId.get(id);
      const p = m?.parent ? byId.get(m.parent) : undefined;
      if (!m || !p || p.enabled || out.includes(p.id)) continue;
      out.push(p.id);
      notes.push(`Turned on ${p.name} too, since ${m.name} is a sub-mod`);
    }
    for (const m of list) {
      if (m.parent && out.includes(m.parent) && !out.includes(m.id) && !m.enabled && offWithParent.has(m.id)) { out.push(m.id); offWithParent.delete(m.id); notes.push(`Turned the sub-mod ${m.name} back on`); }
    }
  } else {
    for (const m of list) {
      if (m.parent && ids.includes(m.parent) && !out.includes(m.id) && m.enabled) { out.push(m.id); offWithParent.add(m.id); notes.push(`Turned off the sub-mod ${m.name} too`); }
    }
  }
  return { ids: out, notes };
}

/** Switch to a profile: save the one in use, then turn mods on and off to match (a mod with no row is off). */
async function activate(id: number): Promise<SwitchReport> {
  // the renames, as the real switch reports them
  for (let i = 1; i <= 8; i++) { await demoWait(60); demoEmit("work-progress", { key: "profile_activate", value: i / 9 }); }
  const p = findProfile(Number(id));
  const list = profilesOf(p.game);
  const out = list.find((x) => x.active && x.id !== p.id);
  if (out) { const before = new Map(members.get(out.id) ?? []); capture(out); keepVersion(out, "switch", before); }
  for (const x of list) x.active = x.id === p.id;
  const rows = members.get(p.id) ?? new Map<string, boolean>();
  const ons: string[] = [], offs: string[] = [];
  for (const m of mods(p.game)) {
    // a mod the profile has no row for is off in it
    const want = rows.get(m.id) ?? false;
    if (want !== m.enabled) (want ? ons : offs).push(m.id);
  }
  const a = setEnabled(p.game, offs, false, false);
  const b = setEnabled(p.game, ons, true, false);
  return { profile: stamp(p), change: { changed: [...a.changed, ...b.changed], removed: [], notes: [...a.notes, ...b.notes] } };
}

export function registerLibraryDemo() {
  if (!demoDb.mods.has("zzz")) {
    setMods("zzz", [...seedMods("zzz", ZZZ), ...looseMods("zzz", ZZZ_LOOSE), ...pieceMods("zzz", ZZZ_PIECES), ...placedMods("zzz")]);
    setMods("gi", seedMods("gi", GI));
    setMods("ww", seedMods("ww", WW));
    setMods("hsr", seedMods("hsr", HSR));
    setMods("ef", seedMods("ef", EF));
    setMods("hi3", seedMods("hi3", HI3));
    for (const [game, seeds] of [["sp", SP], ["nte", NTE]] as const) { const all = seedMods(game, seeds), code = codeSeeds(game, all[0]); setMods(game, [...code, ...all.filter((m) => !code.some((c) => c.id === m.id))]); }
    const casts: Record<string, CharSeed[]> = { zzz: ZZZ_CHARS, gi: GI_CHARS, ww: WW_CHARS, hsr: HSR_CHARS, ef: EF_CHARS, hi3: HI3_CHARS, sp: SP_CHARS, nte: NTE_CHARS };
    for (const [game, cast] of Object.entries(casts)) setMods(game, bigLibrary(mods(game), cast));
    for (const game of ["zzz", "gi", "ww", "hsr", "ef", "hi3", "sp", "nte"]) for (const m of mods(game)) demoOutfit(game, m);
    // a new player has none yet (scenario.ts `?first=`)
    if (firstScenario) for (const game of Object.keys(casts)) demoStock(game, mods(game));
    for (const [game, list] of Object.entries(REMOVED)) {
      for (const [gbId, days, where] of list) {
        const m = mods(game).find((x) => x.source?.modId === gbId);
        if (!m) continue;
        setMods(game, mods(game).filter((x) => x !== m));
        const t = { id: nextTrash++, game, modId: m.id, name: m.name, originalRel: m.relPath, size: m.sizeBytes, reason: "removed", removedAt: demoNow() - days * 86400, mod: m };
        if (where === "trash") trash.push(t);
        else archived.push(toArchive(t));
      }
    }
    demoDb.characters.set("zzz", chars(ZZZ_CHARS));
    demoDb.characters.set("gi", chars(GI_CHARS));
    demoDb.characters.set("ww", chars(WW_CHARS));
    demoDb.characters.set("hsr", chars(HSR_CHARS));
    demoDb.characters.set("ef", chars(EF_CHARS));
    demoDb.characters.set("hi3", chars(HI3_CHARS));
    demoDb.characters.set("sp", chars(SP_CHARS));
    demoDb.characters.set("nte", chars(NTE_CHARS));
    // a new player has marked nobody and has no profiles of their own
    if (!firstScenario) {
      demoDb.owned.set("gi", new Set(["Raiden Shogun", "Nahida", "Furina", "Zhongli", "Venti"]));
      demoDb.owned.set("zzz", new Set(["Ellen Joe", "Jane Doe", "Hoshimi Miyabi", "Belle", "Anby Demara", "Lighter"]));
      demoDb.owned.set("ww", new Set(["Rover Female", "Jinhsi", "Changli", "Verina"]));
    }
    // two profiles per game: what is on now, and a second one
    const second: Record<string, [string, string, string, string]> = {
      zzz: ["Victoria Housekeeping", "icon:fish", "#3aa7a3", "Ellen, Lycaon's crew, and the maid outfits"],
      gi: ["Fontaine nights", "icon:waves", "#4f7cff", "Furina and Arlecchino skins for the Fontaine quests"],
      ww: ["Beach day", "icon:umbrella", "#ffb547", "Summer outfits only"],
      hsr: ["Express nights", "icon:moon", "#a596f5", "Robin and Acheron for the long fights"],
      ef: ["Off duty", "icon:coffee", "#f2e33a", "Casual clothes for the base"],
      sp: ["Undercover", "icon:star", "#d9b765", "Out of uniform"],
      nte: ["Night drive", "icon:moon", "#fe478f", "Coats and cars for the city"],
      hi3: ["Horns", "icon:flame", "#59c3f5", "Mei and Kiana, the Astutes set"],
    };
    for (const game of firstScenario ? [] : ["zzz", "gi", "ww", "hsr", "ef", "hi3", "sp", "nte"]) {
      const list = profilesOf(game);
      const first = list[0]!;
      first.icon = "icon:star"; first.color = "#8b5cf6"; first.description = "What I play with most days";
      first.banner = mods(game).find((m) => m.enabled)?.preview ?? null;
      const [name, icon, color, description] = second[game]!;
      const p = newProfile(game, name, { icon, color, description, banner: mods(game)[1]?.preview ?? null, updatedAt: demoNow() - 86400 * 4 });
      // a different loadout: the first mod of each character turned off, the second on
      const seen = new Set<string>();
      members.set(p.id, new Map(mods(game).map((m) => {
        const c = m.character ?? m.id;
        const on = seen.has(c);
        seen.add(c);
        return [m.id, on];
      })));
      list.push(p);
      const old = newProfile(game, "Old loadout", { icon: "icon:sun", color: "#22c55e", hidden: true });
      deletedProfiles.push({ id: nextTrash++, at: demoNow() - 86400 * 12, snap: { profile: old, mods: mods(game).slice(0, 4).map((m) => ({ modId: m.id, enabled: true })), vars: [] } });
    }
  }

  registerOwnedDemo();
  registerDemo({
    library_list: ({ game }) => mods(String(game)).map(withParts),
    library_scan: async ({ game }) => {
      const g = demoDb.games.find((x) => x.id === game);
      if (g && !g.modsDir) throw { kind: "not_set_up", message: `${g.name} has no mod loader folder yet. Settings, Games installs the mod loader or finds the folder` };
      // the backend reads each mod found in turn, and Rescan's button fills as it goes
      const list = mods(String(game));
      await demoCount("library_scan", list.length, 450);
      if (!list.length) await demoWait(450);
      return list.map(withParts);
    },
    mod_get: ({ game, id }) => withParts(findMod(String(game), String(id))),
    mod_parts: ({ game, id }) => partsOf(findMod(String(game), String(id))).map((p) => ({ ...p })),
    mods_merge: async ({ game, ids }) => {
      await demoWait(200);
      const g = String(game);
      const list = ((ids as string[]) ?? []).map((id) => findMod(g, id));
      if (list.length < 2) throw err("Pick at least two mods to combine");
      const lead = list.find((m) => m.enabled) ?? list[0]!;
      const rest = list.filter((m) => m !== lead);
      const names = [lead, ...rest].map((m) => m.name);
      const cut = lead.name.lastIndexOf(" - ");
      const prefix = cut > 0 && names.every((n) => n.startsWith(lead.name.slice(0, cut + 3))) ? lead.name.slice(0, cut + 3) : "";
      const name = prefix ? prefix.slice(0, -3) : lead.name;
      demoSetParts(lead.id, names.map((n) => n.slice(prefix.length)));
      Object.assign(lead, { name, folder: name, relPath: `${lead.group ?? "Other"}/${name}`, enabled: true, parts: list.length, iniCount: list.reduce((n, m) => n + m.iniCount, 0) });
      setMods(g, mods(g).filter((m) => !rest.includes(m)));
      return { changed: [{ ...lead }], removed: rest.map((m) => m.id), notes: [`Combined ${list.length} mods into ${name}`] };
    },
    mods_splits: ({ game }) => demoSplits(String(game)),
    mods_put_together: async ({ game, folders }): Promise<SplitsDone> => {
      const g = String(game), out: SplitsDone = { mods: [], notes: [], undo: [mods(g).map((m) => ({ ...m }))] };
      const list = demoSplits(g).filter((s) => (folders as string[]).includes(s.folder));
      await demoCount("mods_put_together", list.length, 250);
      for (const s of list) {
        const own = s.parts.map((p) => findMod(g, p.id)), lead = own.find((m) => m.enabled) ?? own[0]!;
        demoSetParts(lead.id, s.parts.map((p) => p.name));
        Object.assign(lead, { name: s.name, folder: s.name, relPath: s.folder, group: lead.character ?? null, preview: s.preview, parts: own.length, iniCount: own.length });
        setMods(g, mods(g).filter((m) => m === lead || !own.includes(m)));
        out.mods.push(lead.id);
        demoSplitsLeft.add(`${g}/${s.folder}`);
      }
      return out;
    },
    mods_take_apart: async ({ game, undo }): Promise<ModChange> => {
      await demoWait(200);
      setMods(String(game), (undo as ModEntry[][])[0]!.map((m) => ({ ...m })));
      return { changed: [], removed: [], notes: [] };
    },
    mods_leave_splits: ({ game, folders }) => { for (const f of folders as string[]) demoSplitsLeft.add(`${String(game)}/${f}`); },
    mod_set_part: async ({ game, id, folder, on }) => {
      await demoWait(120);
      const m = findMod(String(game), String(id));
      const part = partsOf(m).find((p) => p.folder === folder);
      if (!part) throw err("That part isn't in the mod anymore. Reopen it to refresh the list");
      part.enabled = !!on;
      part.folder = on ? part.name : `DISABLED ${part.name}`;
      m.iniCount = partsOf(m).filter((p) => p.enabled).reduce((n, p) => n + p.iniCount, 0);
      return withParts(m);
    },
    mods_set_enabled: async ({ game, ids, on, turnOffOthers, states }) => {
      await demoWait(120);
      if (states) return putBack(String(game), states as ModStates);
      return noted(String(game), (): ModChange => {
        const fam = withFamily(String(game), (ids as string[]) ?? [], !!on);
        const others = typeof turnOffOthers === "boolean" ? turnOffOthers : oneSkinOn(String(game));
        const left = on ? leaveGroups(String(game), fam.ids, turnOffOthers === false) : [];
        const change = setEnabled(String(game), fam.ids, !!on, !!on && others);
        for (const id of left) if (!change.changed.some((m) => m.id === id)) change.changed.push({ ...findMod(String(game), id) });
        change.notes.unshift(...fam.notes);
        // demo Conflict counts are fixed, so no other mod's count moves
        return { ...change, recounted: [] };
      });
    },
    mods_together: async ({ game, ids }) => {
      await demoWait(60);
      const on: ModEntry[] = [], out: string[] = [];
      for (const id of (ids as string[]) ?? []) {
        const own = mods(String(game)).find((m) => m.id === id), m = mods(String(game)).find((x) => x.id === own?.parent) ?? own;
        if (!m || on.some((o) => sameSkin(o, m))) continue;
        on.push(m);
        out.push(id);
      }
      return out;
    },
    mods_off_for: ({ game, ids }) => {
      const all = mods(String(game)), on = all.filter((m) => m.enabled && !m.parent).sort((a, b) => b.installedAt - a.installedAt);
      return Object.fromEntries(((ids as string[]) ?? []).flatMap((id) => {
        const m = all.find((x) => x.id === id), by = m && !m.enabled && !m.parent && on.find((o) => sameSkin(o, m));
        return by ? [[id, by.id]] : [];
      }));
    },
    mods_overlapping: async ({ game, ids, others }) => { await demoWait(60); return demoOverlapping(String(game), (ids as string[]) ?? [], (others as string[]) ?? []); },
    mod_update_meta: ({ game, id, patch }) => {
      const m = findMod(String(game), String(id));
      const p = (patch ?? {}) as MetaPatch;
      const text = (s: string) => s.trim() || null;
      if (p.pick !== undefined) versionPicks.set(`${String(game)}|${m.id}`, p.pick);
      if (p.name !== undefined) m.name = p.name.trim() || stripOff(m.folder);
      if (p.character !== undefined) m.character = text(p.character);
      if (p.tags !== undefined) m.tags = [...new Map(p.tags.map((t) => t.trim()).filter(Boolean).map((t) => [t.toLowerCase(), t])).values()];
      if (p.notes !== undefined) m.notes = text(p.notes);
      if (p.favorite !== undefined) m.favorite = p.favorite;
      if (p.nsfw !== undefined) m.nsfw = p.nsfw;
      if (p.noAutoFix !== undefined) m.noAutoFix = p.noAutoFix;
      if (p.version !== undefined) m.version = text(p.version);
      if (p.outfit !== undefined) { if (p.outfit) outfitPicks.set(m.id, p.outfit); else outfitPicks.delete(m.id); }
      if (p.outfit !== undefined || p.character !== undefined || p.name !== undefined) demoOutfit(String(game), m);
      if (p.parent !== undefined) {
        const all = mods(String(game));
        const pick = p.parent ? all.find((x) => x.id === p.parent) : undefined;
        if (p.parent && !pick) throw err("That mod isn't in the library anymore");
        const root = pick ? rootOf(pick) : null;
        if (root === m.id) throw err(`${pick!.name} is already a sub-mod of ${m.name}`);
        if (root && all.some((x) => x.parent === m.id)) throw err(`${m.name} already has sub-mods, so it can't be a sub-mod`);
        m.parent = root;
        offWithParent.delete(m.id);
        // a sub-mod stops switching in game (backend update_meta): one on standby goes off, as it shows
        if (root && liveHooks.live?.(String(game)).has(m.id)) {
          if (m.standby) setFolders(String(game), [m.id], false, false);
          liveHooks.release?.(String(game), [m.id]);
        }
      }
      return { ...m };
    },
    // the browser has no files to copy: a pasted or dropped image becomes a blob URL, the old preview is remembered
    mod_set_preview: () => { throw err("Picking a file needs the app. Paste or drop an image here instead"); },
    mod_set_preview_data: async ({ game, id, data, ext }) => {
      await demoWait(120);
      const g = String(game);
      const m = findMod(g, String(id));
      const type = String(ext) === "jpg" ? "image/jpeg" : `image/${String(ext)}`;
      if (!m.customPreview) keptPreview.set(m.id, m.preview);
      else if (m.preview?.startsWith("blob:")) URL.revokeObjectURL(m.preview);
      m.preview = URL.createObjectURL(new Blob([new Uint8Array(data as number[])], { type }));
      m.customPreview = true;
      onChange(g, { changed: [{ ...m }], removed: [], notes: [] });
      return { ...m };
    },
    mod_custom_preview: async ({ game, id }) => {
      const m = findMod(String(game), String(id));
      if (!m.customPreview || !m.preview) return new ArrayBuffer(0);
      return (await fetch(m.preview)).arrayBuffer();
    },
    mod_clear_preview: ({ game, id }) => {
      const g = String(game);
      const m = findMod(g, String(id));
      if (m.customPreview) {
        if (m.preview?.startsWith("blob:")) URL.revokeObjectURL(m.preview);
        m.preview = keptPreview.get(m.id) ?? null;
        keptPreview.delete(m.id);
        m.customPreview = false;
        onChange(g, { changed: [{ ...m }], removed: [], notes: [] });
      }
      return { ...m };
    },
    mods_remove: async ({ game, ids }) => {
      await demoWait(160);
      const g = String(game);
      return noted(g, (): ModChange => {
        const gone = new Set((ids as string[]) ?? []);
        const removed: string[] = [];
        // a live skin that shows goes off by keys first (backend live::before_remove)
        const live = liveHooks.live?.(g);
        const shown = mods(g).filter((m) => gone.has(m.id) && m.enabled && live?.has(m.id)).map((m) => m.id);
        if (shown.length) setEnabled(g, shown, false, false);
        for (const m of mods(g)) {
          if (!gone.has(m.id)) continue;
          trash.unshift({ id: nextTrash++, game: g, modId: m.id, name: m.name, originalRel: m.relPath, size: m.sizeBytes, reason: "removed", removedAt: demoNow(), mod: { ...m } });
          removed.push(m.id);
        }
        setMods(g, mods(g).filter((m) => !gone.has(m.id)));
        purgeExpired();
        return { changed: [], removed, notes: [], recounted: [] };
      });
    },
    trash_list: ({ game }) => { purgeExpired(); return trash.filter((t) => t.game === game).map(({ mod: _mod, ...t }) => t); },
    trash_restore: ({ id }) => {
      const at = trash.findIndex((t) => t.id === Number(id));
      if (at < 0) throw err("That mod's files aren't in the trash anymore");
      const [t] = trash.splice(at, 1);
      const m = { ...t!.mod }, newer = t!.reason === "replaced" ? mods(t!.game).find((x) => x.id === m.id) : undefined;
      // the copy another file took the place of: the two change places
      if (newer) { demoReplaced(newer); setMods(t!.game, mods(t!.game).filter((x) => x !== newer)); m.enabled = newer.enabled; }
      if (mods(t!.game).some((x) => x.id === m.id)) m.id = demoId();
      setMods(t!.game, [m, ...mods(t!.game)]);
      const change: ModChange = { changed: [{ ...m }], removed: [], notes: [] };
      onChange(t!.game, change);
      return change;
    },
    trash_purge: ({ id }) => {
      if (id === null || id === undefined) return purgeExpired();
      const at = trash.findIndex((t) => t.id === Number(id));
      if (at < 0) return 0;
      purgeOne(at);
      return 1;
    },
    // removed mods: files in the trash first, then details only (LIBRARY's Archive tab)
    archive_list: ({ game }) => {
      purgeExpired();
      const g = game === null || game === undefined ? null : String(game);
      const fromTrash: ArchiveEntry[] = trash.filter((t) => g === null || t.game === g).map((t) => ({
        ...archiveFields(t), key: `t${t.id}`, trashId: t.id, archiveId: null, filesUntil: t.removedAt + staysFor(t),
        path: `%APPDATA%\\gachamod\\trash\\${t.game}\\${t.id}\\${t.mod.folder}`,
      }));
      return [...fromTrash, ...archived.filter((a) => g === null || a.game === g)].sort((a, b) => b.removedAt - a.removedAt);
    },
    archive_forget: ({ keys }) => {
      let n = 0;
      for (const k of (keys as string[]) ?? []) {
        const id = Number(k.slice(1));
        const list: Array<{ id?: number; archiveId?: number | null }> = k.startsWith("t") ? trash : archived;
        const at = k.startsWith("t") ? trash.findIndex((t) => t.id === id) : archived.findIndex((a) => a.archiveId === id);
        if (at >= 0) { list.splice(at, 1); n++; }
      }
      return n;
    },
    mod_fetch_preview: async ({ game, id, url }) => {
      await demoWait(300);
      const g = String(game);
      const m = findMod(g, String(id));
      if (!m.customPreview) m.preview = String(url);
      onChange(g, { changed: [{ ...m }], removed: [], notes: [] });
      return { ...m };
    },
    characters_list: ({ game }) => {
      const g = String(game);
      const out = (demoDb.characters.get(g) ?? []).map((c) => ({ ...c, modCount: 0, enabledCount: 0 }));
      const index = new Map(out.map((c, i) => [c.name.toLowerCase(), i]));
      for (const m of mods(g)) {
        if (!m.character) continue;
        let i = index.get(m.character.toLowerCase());
        if (i === undefined) { out.push({ name: m.character, gbCategoryId: null, icon: null, modCount: 0, enabledCount: 0 }); i = out.length - 1; index.set(m.character.toLowerCase(), i); }
        out[i]!.modCount++;
        if (m.enabled) out[i]!.enabledCount++;
      }
      return out.sort((a, b) => b.enabledCount - a.enabledCount || b.modCount - a.modCount || a.name.localeCompare(b.name));
    },
    characters_sync: ({ game, list }) => {
      demoDb.characters.set(String(game), ((list as CharacterRef[]) ?? []).map((c) => ({ name: c.name, gbCategoryId: c.gbCategoryId ?? null, icon: c.icon ?? null, modCount: 0, enabledCount: 0 })));
    },
    mods_mark_updates: ({ game, ids }) => {
      const want = new Set((ids as string[]) ?? []);
      for (const m of mods(String(game))) m.updateAvailable = want.has(m.id);
    },

    mods_set_pages: ({ game, links, itself }) => (links as Array<{ id: string; source: ModEntry["source"] }>).flatMap((l) => {
      const m = mods(String(game)).find((x) => x.id === l.id);
      if (!m || (itself && (m.source || m.noPage))) return [];
      Object.assign(m, { source: l.source, noPage: !l.source || undefined, updateAvailable: false });
      return [{ ...m }];
    }),

    profiles_list: ({ game }) => profilesOf(String(game)).map(stamp),
    profiles_reorder: ({ game, ids }) => {
      const list = profilesOf(String(game));
      const placed: Profile[] = [];
      for (const id of (ids as number[] | undefined) ?? []) {
        const p = list.find((x) => x.id === Number(id));
        if (p && !placed.includes(p)) placed.push(p);
      }
      list.splice(0, list.length, ...placed, ...list.filter((p) => !placed.includes(p)));
      return list.map(stamp);
    },
    profile_create: ({ game, name, copyFrom }) => {
      const g = String(game);
      const list = profilesOf(g);
      const p = newProfile(g, freeName(g, String(name ?? "")));
      if (copyFrom !== null && copyFrom !== undefined) {
        const src = findProfile(Number(copyFrom));
        Object.assign(p, { icon: src.icon, color: src.color, banner: src.banner, description: src.description, updatedAt: src.updatedAt });
        members.set(p.id, new Map(members.get(src.id) ?? []));
      } else capture(p);
      list.push(p);
      return stamp(p);
    },
    profile_update: ({ id, patch }) => {
      const p = findProfile(Number(id));
      const q = (patch ?? {}) as ProfilePatch;
      const text = (v: string | undefined, old: string | null) => (v === undefined ? old : v.trim() || null);
      if (q.name !== undefined && q.name.trim()) p.name = freeName(p.game, q.name, p.id);
      p.icon = text(q.icon, p.icon);
      p.color = text(q.color, p.color);
      p.banner = text(q.banner, p.banner);
      p.description = text(q.description, p.description);
      if (q.hotkey !== undefined) {
        const h = q.hotkey.trim();
        if (h && !/(^|\+)(Ctrl|Alt|Win)\+/.test(h)) throw err(`${h} needs Ctrl, Alt, or Win with it`);
        if (h) for (const o of profilesOf(p.game)) if (o.hotkey === h) o.hotkey = null;
        p.hotkey = h || null;
      }
      if (q.hidden !== undefined) p.hidden = q.hidden;
      return stamp(p);
    },
    profile_delete: async ({ id, keep }): Promise<SwitchReport | null> => {
      const p = findProfile(Number(id));
      const list = profilesOf(p.game);
      if (list.length <= 1) throw err("This is the only profile. Make another one first, then delete this one", "conflict");
      const at = list.indexOf(p);
      // the profile in use: switch to the next one first, so the game matches the profile in use
      const near = [...list.slice(at + 1), ...list.slice(0, at).reverse()];
      const next = p.active ? near.find((x) => !x.hidden) ?? near[0] : undefined;
      const r = next ? await activate(next.id) : null;
      if (keep) deletedProfiles.unshift({ id: nextTrash++, at: demoNow(), snap: snapshotOf(p) });
      list.splice(list.indexOf(p), 1);
      members.delete(p.id);
      return r;
    },
    profile_activate: async ({ id }) => { const r = await activate(Number(id)); gameHooks.changed?.(r.profile.game); return r; },
    // pretend another app holds Ctrl+Alt+T, so the "taken" mark can be seen in the browser
    hotkeys_pause: () => [],
    hotkeys_sync: () => {
      const all = [...demoDb.profiles.values()].flat().map((p) => p.hotkey);
      return all.includes("Ctrl+Alt+T") ? [{ combo: "Ctrl+Alt+T", reason: "Ctrl+Alt+T is used by another app, so it can't switch profiles. Pick another key" }] : [];
    },
    profile_capture: ({ id }) => {
      const p = findProfile(Number(id));
      const before = new Map(members.get(p.id) ?? []);
      capture(p);
      keepVersion(p, "capture", before);
      return stamp(p);
    },
    profile_snapshot: ({ id }): Snapshot => snapshotOf(findProfile(Number(id))),
    profile_restore: ({ snapshot }) => restoreProfile(snapshot as Snapshot),
    profiles_deleted: ({ game }): DeletedProfile[] => goneOf(String(game)).map((d) => {
      const ids = new Set(mods(d.snap.profile.game).map((m) => m.id));
      return { id: d.id, profile: { ...d.snap.profile, modCount: d.snap.mods.filter((m) => m.enabled && ids.has(m.modId)).length }, deletedAt: d.at,
        daysLeft: Math.max(1, Math.ceil((d.at + DELETED_DAYS * 86400 - demoNow()) / 86400)) };
    }),
    profile_restore_deleted: ({ id }) => {
      const d = [...demoDb.profiles.keys()].flatMap(goneOf).find((x) => x.id === Number(id));
      if (!d) throw err("That profile isn't there anymore");
      deletedProfiles.splice(deletedProfiles.indexOf(d), 1);
      const s = d.snap.profile;
      return restoreProfile({ ...d.snap, profile: { ...s, hotkey: profilesOf(s.game).some((p) => p.hotkey === s.hotkey) ? null : s.hotkey } });
    },
    profile_set_mods: async ({ profileId, modIds, enabled }): Promise<SwitchReport> => {
      await demoWait(120);
      const p = findProfile(Number(profileId));
      const known = new Set(mods(p.game).map((m) => m.id));
      const asked = (modIds as string[] | undefined) ?? [];
      const ids = asked.filter((m) => known.has(m));
      if (!ids.length && asked.length) throw err("Those mods aren't in the library anymore. Rescan to refresh the list");
      let change: ModChange = { changed: [], removed: [], notes: [] };
      if (p.active) change = setEnabled(p.game, ids, !!enabled, false);
      else {
        const rows = members.get(p.id) ?? new Map<string, boolean>();
        const before = new Map(rows);
        for (const m of ids) rows.set(m, !!enabled);
        members.set(p.id, rows);
        p.updatedAt = demoNow();
        keepVersion(p, "edit", before);
      }
      return { profile: stamp(p), change };
    },
    profile_versions: ({ id }): ProfileVersion[] => {
      const p = findProfile(Number(id));
      const names = new Map(mods(p.game).map((m) => [m.id, m.name]));
      const named = (ids: string[]) => ids.flatMap((x) => names.get(x) ?? []).sort((a, b) => a.toLowerCase().localeCompare(b.toLowerCase()));
      let newer = onIds(members.get(p.id));
      return (versionsOf.get(p.id) ?? []).map((v) => {
        const was = onIds(v.rows);
        const out: ProfileVersion = { id: v.id, profileId: p.id, at: v.at, why: v.why, mods: [...was].filter((x) => names.has(x)).length,
          added: named([...newer].filter((x) => !was.has(x))), removed: named([...was].filter((x) => !newer.has(x))), options: false };
        newer = was;
        return out;
      });
    },
    profile_restore_version: async ({ versionId }): Promise<SwitchReport> => {
      await demoWait(240);
      let found: { p: Profile; v: DemoVersion } | null = null;
      for (const [pid, list] of versionsOf) {
        const v = list.find((x) => x.id === Number(versionId));
        if (v) { found = { p: findProfile(pid), v }; break; }
      }
      if (!found) throw err("That version of the profile isn't kept anymore");
      const { p, v } = found;
      const rows = members.get(p.id) ?? new Map<string, boolean>();
      const before = new Map(rows);
      for (const [mid, on] of v.rows) rows.set(mid, on);
      members.set(p.id, rows);
      p.updatedAt = demoNow();
      keepVersion(p, "restore", before);
      let change: ModChange = { changed: [], removed: [], notes: [] };
      if (p.active) {
        const ons: string[] = [], offs: string[] = [];
        for (const m of mods(p.game)) {
          const want = rows.get(m.id) ?? m.enabled;
          if (want !== m.enabled) (want ? ons : offs).push(m.id);
        }
        const a = setEnabled(p.game, offs, false, false);
        const b = setEnabled(p.game, ons, true, false);
        change = { changed: [...a.changed, ...b.changed], removed: [], notes: [...a.notes, ...b.notes] };
      }
      return { profile: stamp(p), change };
    },
    profile_stays_on: () => [],
    profile_members: ({ id }) => {
      const p = findProfile(Number(id));
      const rows = members.get(p.id);
      const ids = new Set(mods(p.game).map((m) => m.id));
      return rows ? [...rows].filter(([mid, on]) => on && ids.has(mid)).map(([mid]) => mid) : [];
    },
  });
}

// ── the archive: removed mods whose trash files are gone, kept with their settings (backend: library/removed.rs) ──

const archived: ArchiveEntry[] = [];
let nextArchive = 1;
function trashDays() {
  const d = Number(demoDb.settings.get("trash.days") ?? 0);
  return Number.isFinite(d) ? Math.min(Math.max(Math.round(d), 0), 3650) : 14;
}

function archiveFields(t: TrashEntry & { mod: ModEntry }) {
  const m = t.mod;
  return {
    game: t.game, modId: t.modId, name: t.name, character: m.character, source: m.source, preview: m.preview, nsfw: m.nsfw, tags: m.tags,
    favorite: m.favorite, sizeBytes: t.size, removedAt: t.removedAt, reason: t.reason, hasOptions: m.hasKeys,
  };
}

function toArchive(t: TrashEntry & { mod: ModEntry }): ArchiveEntry {
  const id = nextArchive++;
  return { ...archiveFields(t), key: `a${id}`, trashId: null, archiveId: id, filesUntil: null, path: null };
}

/** Files leave the trash; the details move to the archive unless the mod is in the library again. */
function purgeOne(at: number) {
  const [t] = trash.splice(at, 1);
  if (!t || t.reason === "replaced" || mods(t.game).some((m) => m.id === t.modId)) return;
  for (let i = archived.length - 1; i >= 0; i--) if (archived[i]!.modId === t.modId) archived.splice(i, 1);
  archived.push(toArchive(t));
}

/** Undo has a removed mod's files for ten minutes, except one that was asked about (backend: library/removed.rs waits_for_undo). */
const staysFor = (t: { mod: ModEntry }) => Math.max(trashDays() * 86400, t.mod.source || demoDb.settings.get("trash.unsourced") !== "delete" ? 600 : 0);
function purgeExpired(): number {
  let n = 0;
  for (let i = trash.length - 1; i >= 0; i--) if (trash[i]!.removedAt + staysFor(trash[i]!) <= demoNow()) { purgeOne(i); n++; }
  return n;
}

/** For a demo install: the copy it takes the place of goes to the trash. Returns its number there. */
export function demoReplaced(m: ModEntry): number {
  trash.unshift({ id: nextTrash++, game: m.game, modId: m.id, name: m.name, originalRel: m.relPath, size: m.sizeBytes, reason: "replaced", removedAt: demoNow(), mod: { ...m } });
  return trash[0]!.id;
}

/** For a demo install: a removed copy of the same GameBanana mod comes back with its id and details, as the
 *  backend's install does. Returns the mod to add (the same object when nothing matches). */
export function demoRestoreRemoved(game: string, m: ModEntry): ModEntry {
  const gb = m.source?.modId;
  if (!gb) return m;
  const at = trash.findIndex((t) => t.game === game && t.reason !== "replaced" && t.mod.source?.modId === gb);
  const fromTrash = at >= 0 ? trash.splice(at, 1)[0] : undefined;
  const ai = fromTrash ? -1 : archived.findIndex((a) => a.game === game && a.source?.modId === gb);
  const old = fromTrash ? archiveFields(fromTrash) : ai >= 0 ? archived.splice(ai, 1)[0] : undefined;
  if (!old) return m;
  return { ...m, id: old.modId, name: old.name || m.name, character: old.character ?? m.character, tags: old.tags, favorite: old.favorite, nsfw: m.nsfw || old.nsfw };
}

// ── owned characters and other managers (owned.rs, managers.rs) ──

const ownedOf = (game: string) => {
  let s = demoDb.owned.get(game);
  if (!s) { s = new Set(); demoDb.owned.set(game, s); }
  return s;
};
const normName = (s: string) => s.toLowerCase().replace(/[^\p{L}\p{N}]/gu, "");
/** A few of the alias table's names, enough for the demo. The app reads the full tables in gacha-core. */
const DEMO_AKA: Record<string, string[]> = {
  "Raiden Shogun": ["Ei", "Raiden", "Baal", "Shougun"], "Kamisato Ayaka": ["Ayaka"], "Kaedehara Kazuha": ["Kazuha"], "Yae Miko": ["Yae", "Miko"],
  "Aether": ["PlayerBoy"], "Lumine": ["PlayerGirl"], "Anby Demara": ["Anby", "Anbi"], "Hoshimi Miyabi": ["Miyabi"], "Ellen Joe": ["Ellen"],
  "Jane Doe": ["Jane"], "Nekomiya Mana": ["Nekomata"], "Rover Female": ["Female Rover"], "Rover Male": ["Male Rover"], "Jinhsi": ["Jinxi"],
};
const TRAVELER = /^traveler(anemo|geo|electro|dendro|hydro|pyro|cryo)?$/;

function demoNames(text: string): { format: string; game: string | null; names: string[] } {
  let v: unknown;
  try { v = JSON.parse(text.replace(/^\uFEFF/, "")); } catch {
    const names = text.split(/[\n\r,;\t|]/).map((s) => s.trim().replace(/^[-*\u2022]\s*/, "").replace(/^\d+[.)]\s*/, "")).filter(Boolean);
    return { format: "list of names", game: null, names };
  }
  const o = (v ?? {}) as { format?: string; characters?: Array<{ key?: string }> };
  const byFormat: Record<string, string> = { GOOD: "gi", SROD: "hsr", ZOD: "zzz" };
  const f = String(o.format ?? "").toUpperCase();
  if (f === "GACHAMOD") {
    const g = (o as { game?: unknown }).game;
    return { format: "gachamod list", game: typeof g === "string" ? g : null, names: ((o.characters ?? []) as unknown[]).filter((x): x is string => typeof x === "string") };
  }
  if (byFormat[f]) return { format: f, game: byFormat[f]!, names: (o.characters ?? []).map((c) => String(c.key ?? "")).filter(Boolean) };
  const names: string[] = [];
  const walk = (x: unknown, key: string, depth: number) => {
    if (depth > 10) return;
    if (Array.isArray(x)) x.forEach((y) => (typeof y === "string" ? names.push(y) : walk(y, key, depth + 1)));
    else if (x && typeof x === "object") for (const [k, y] of Object.entries(x)) walk(y, k.toLowerCase(), depth + 1);
    else if (typeof x === "string" && ["name", "key", "character", "charactername"].includes(key)) names.push(x);
  };
  walk(v, "", 0);
  return { format: "JSON file", game: null, names };
}

function demoResolve(game: string, names: string[]): { found: string[]; unknown: string[] } {
  const roster = (demoDb.characters.get(game) ?? []).map((c) => c.name);
  const index = new Map<string, string[]>();
  for (const n of roster) {
    index.set(normName(n), [n]);
    for (const a of DEMO_AKA[n] ?? []) index.set(normName(a), [n]);
  }
  if (game === "gi") index.set("traveler", roster.filter((n) => n === "Aether" || n === "Lumine"));
  const found = new Set<string>();
  const unknown = new Set<string>();
  for (const raw of names) {
    const k = normName(raw);
    const hit = index.get(TRAVELER.test(k) ? "traveler" : k)
      ?? [...index.entries()].filter(([key]) => key.length >= 5 && k.includes(key)).map(([, v]) => v).sort((a, b) => b[0]!.length - a[0]!.length)[0];
    if (hit?.length) hit.forEach((n) => found.add(n));
    else unknown.add(raw);
  }
  return { found: [...found], unknown: [...unknown] };
}

const foreignDone = new Set<string>();

/** Mods called "body", "face" or "hair" in one folder are a split mod, as in the app. The demo has none until one is
 *  made (the developer console). */
const demoSplitsLeft = new Set<string>();
function demoSplits(game: string): Split[] {
  const by = new Map<string, ModEntry[]>();
  for (const m of mods(game)) if (m.group && /^(body|face|hair)$/i.test(m.name)) by.set(m.group, [...(by.get(m.group) ?? []), m]);
  return [...by].filter(([f, l]) => l.length > 1 && !demoSplitsLeft.has(`${game}/${f}`)).map(([f, l]) => ({
    folder: f, name: f.split("/").pop()!, character: l[0]!.character, preview: l.find((m) => m.preview)?.preview ?? null,
    page: l[0]!.source?.modId ?? null, nsfw: l.some((m) => m.nsfw), parts: l.map((m) => ({ id: m.id, name: m.name, now: m.enabled, on: true })), apart: [],
  }));
}
const DEMO_FOREIGN: Record<string, ForeignInfo> = {
  gi: { managers: [{ manager: "JASM", mods: 4 }], fillable: 4 },
  zzz: { managers: [{ manager: "XX Mod Manager", mods: 3 }, { manager: "FlairX", mods: 1 }], fillable: 4 },
};

function registerOwnedDemo() {
  registerDemo({
    owned_list: ({ game }) => [...ownedOf(String(game))].sort((a, b) => a.localeCompare(b)),
    owned_set: ({ game, names, owned }) => {
      const s = ownedOf(String(game));
      return ((names as string[]) ?? []).filter((n) => (owned ? !s.has(n) && !!s.add(n) : s.delete(n)));
    },
    owned_import: async ({ game, text }) => {
      await demoWait(250);
      const parsed = demoNames(String(text ?? ""));
      const g = parsed.game ?? String(game);
      const { found, unknown } = demoResolve(g, parsed.names);
      if (!found.length) {
        throw err(unknown.length ? `None of those names matched a character, for example "${unknown[0]}"`
          : "Found no characters in that. Try an export from an optimizer (GOOD, SROD, ZOD), an Enka.Network profile, or a list of names");
      }
      const s = ownedOf(g);
      const added = found.filter((n) => !s.has(n));
      added.forEach((n) => s.add(n));
      const out: OwnedImport = { game: g, format: parsed.format, added, already: found.length - added.length, unknown };
      return out;
    },
    owned_import_file: () => { throw err("The demo can't read files by path. Drop the file on the page instead"); },
    owned_export: ({ game }) => JSON.stringify({ format: "gachamod", version: 1, game, characters: [...ownedOf(String(game))].sort((a, b) => a.localeCompare(b)) }, null, 2),
    owned_export_file: () => { throw err("The demo saves the list as a download instead"); },
    // the demo has no Enka.Network: a few roster characters stand in for the showcase
    owned_fetch: async ({ game, uid }) => {
      await demoWait(700);
      const g = String(game);
      if (!/^\d{6,10}$/.test(String(uid ?? "").trim())) throw err("A UID is the 9 or 10 digit number on your in-game profile");
      const show = (demoDb.characters.get(g) ?? []).map((c) => c.name).slice(0, 6);
      const s = ownedOf(g);
      const added = show.filter((n) => !s.has(n));
      added.forEach((n) => s.add(n));
      const out: OwnedImport = { game: g, format: "Enka.Network profile", added, already: show.length - added.length, unknown: [] };
      return out;
    },
    // reading a mods folder for the first time takes those details in (gacha-core library.rs scan)
    foreign_detect: ({ game }) => (firstScenario || foreignDone.has(String(game)) ? { managers: [], fillable: 0 } : DEMO_FOREIGN[String(game)] ?? { managers: [], fillable: 0 }),
    foreign_import: async ({ game }) => {
      await demoWait(500);
      const g = String(game);
      const info = foreignDone.has(g) ? undefined : DEMO_FOREIGN[g];
      foreignDone.add(g);
      // the details it "brings in": a tag on that many mods, so the message can name and open them
      if (info) demoDb.mods.set(g, mods(g).map((m, i) => (i % 5 === 1 && Math.floor(i / 5) < info.fillable ? { ...m, tags: [...m.tags, "brought in"] } : m)));
      const out: ForeignImport = { changed: info?.fillable ?? 0, managers: info?.managers.map((m) => m.manager) ?? [], undo: info ? [{ rel: g, sidecar: null }] : [], notes: [] };
      return out;
    },
    foreign_undo: ({ game }) => { foreignDone.delete(String(game)); },
  });
}
