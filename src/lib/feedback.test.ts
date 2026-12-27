// What a report notes of a call: enough to follow what happened, nothing that opens an account.
import { expect, it } from "vitest";
import { brief } from "./feedback";

it("keeps links without what follows the question mark", () => {
  expect(brief({ url: "https://site.example/login?state=s3cret&code=1" })).toBe(' {"url":"https://site.example/login?…"}');
  expect(brief({ key: "extensions.sources", value: '["https://a.example/index.json?token=s3cret","https://b.example/x"]' }))
    .toBe(' {"key":"extensions.sources","value":"[\\"https://a.example/index.json?…\\",\\"https://b.example/x\\"]"}');
  expect(brief({ ids: ["a"], text: "really? yes" })).toBe(' {"ids":["a"],"text":"really? yes"}');
});
