// The package in a chatbot's answer: forgiving about the fences and words around the JSON, strict about the JSON.
import { describe, expect, it } from "vitest";
import { parseExtensionReply } from "./extensionReply";
import { permKeys } from "../../lib/extensionPerms";

const files = { "extension.json": "{\n  \"id\": \"a-b\"\n}", "p.js": "const x = `a ${1} {`;\n// ```js\nif (x) { y(); }" };
const json = JSON.stringify({ files }), pretty = JSON.stringify({ files }, null, 2);

describe("an answer that makes an extension", () => {
  it.each([
    ["bare", json],
    ["in a json block", "```json\n" + pretty + "\n```"],
    ["in a block without a name", "```\n" + json + "\n```"],
    ["with words around it", `Here's your extension {v1}:\n\n\`\`\`json\n${pretty}\n\`\`\`\n\nPaste it in and press Make it!`],
    ["after another block", "First the plan:\n```txt\n{ page, script }\n```\nThen:\n```json\n" + pretty + "\n```"],
    ["with Windows line ends", ("```json\n" + pretty + "\n```").replace(/\n/g, "\r\n")],
    ["in longer fences", "````json\n" + pretty + "\n````"],
    ["with words but no fences", "Sure!\n" + json + "\nEnjoy."],
  ])("is read %s", (_, text) => expect(parseExtensionReply(text)).toEqual(files));

  it("takes a manifest written as JSON instead of text", () => {
    expect(JSON.parse(parseExtensionReply(JSON.stringify({ files: { "extension.json": { id: "a-b" }, "p.js": "1" } }))["extension.json"]!)).toEqual({ id: "a-b" });
  });

  it.each([
    ["nothing useful", "I can't do that.", "no JSON"],
    ["other JSON", "{\"changes\":[]}", "no JSON with \"files\""],
    ["a broken string", "{\"files\":{\"p.js\":\"a\nb\"}}", "isn't valid JSON"],
    ["a trailing comma", "{\"files\":{\"p.js\":\"a\",}}", "isn't valid JSON"],
    ["an answer that stops", "```json\n{\"files\":{\"p.js\":\"const x = {}; co", "stops partway"],
    ["fields nobody asked for", JSON.stringify({ files, run: "x" }), "weren't asked for: run"],
    ["a list of files", JSON.stringify({ files: ["a"] }), "should be an object"],
    ["a file that isn't text", JSON.stringify({ files: { "p.js": { a: 1 } } }), "should be the file's text"],
  ])("is refused with a reason: %s", (_, text, why) => expect(() => parseExtensionReply(text)).toThrow(why));
});

it("names permissions as the backend does", () => {
  expect(permKeys({ library: true, player: true, net: ["https://api.example.com"], files: ["%LOCALAPPDATA%/Some App\\exports\\"], manage: ["mods", "menu"] }).sort())
    .toEqual(["files:%localappdata%\\some app\\exports", "library", "manage:menu", "manage:mods", "net:https://api.example.com", "player"]);
});
