// Test helper for backup-test.sh: makes a workspace root doc and one page doc
// in the BlockSuite format that AFFiNE stores, and prints both Yjs updates as
// hex, one per line. Runs inside the AFFiNE container, which has yjs.
//   node backup-test-doc.cjs <doc id> <title> <paragraph text>
const Y = require("yjs");
const [docId, title, text] = process.argv.slice(2);
const root = new Y.Doc();
const page = new Y.Map();
root.getMap("meta").set("pages", new Y.Array());
page.set("id", docId); page.set("title", title); page.set("createDate", Date.now()); page.set("tags", new Y.Array());
root.getMap("meta").get("pages").push([page]);
const doc = new Y.Doc();
const blocks = doc.getMap("blocks");
function block(id, flavour, props, children) {
  const b = new Y.Map();
  blocks.set(id, b);
  b.set("sys:id", id); b.set("sys:flavour", flavour); b.set("sys:version", 1);
  const c = new Y.Array(); b.set("sys:children", c); c.push(children);
  for (const [k, v] of Object.entries(props)) b.set("prop:" + k, v);
}
const t = new Y.Text();
block("page", "affine:page", { title: t }, ["note"]);
t.insert(0, title);
block("note", "affine:note", { xywh: "[0,0,800,95]", background: "--affine-background-secondary-color", index: "a0", hidden: false, displayMode: "both" }, ["para"]);
const p = new Y.Text();
block("para", "affine:paragraph", { type: "text", text: p }, []);
p.insert(0, text);
const hex = (u) => Buffer.from(u).toString("hex");
console.log(hex(Y.encodeStateAsUpdate(root)));
console.log(hex(Y.encodeStateAsUpdate(doc)));
