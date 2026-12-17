// A short sample in each starting language, for the code tests; nothing in
// the app imports it.

/** A short sample in each starting language, by language id; none ends in a line break. */
export const SAMPLES: Record<string, string> = {
  typescript: "const answer: number = 42 // the answer\nexport function twice(n: number): number {\n  return n * 2\n}",
  tsx: 'export const Hello = ({ name }: { name: string }) => <p className="hi">Hello {name}</p>',
  javascript: "/* block\n   comment */\nconst s = `multi\nline ${1 + 2}`\nconsole.log(s, 'done')",
  rust: 'fn main() {\n    let s = "hi";\n    println!("{s}");\n}',
  python: 'def greet(name: str) -> str:\n    """Doc."""\n    return f"hi {name}"',
  go: 'package main\n\nimport "fmt"\n\nfunc main() {\n\tfmt.Println("hi")\n}',
  java: 'public class A {\n  public static void main(String[] args) {\n    System.out.println("hi");\n  }\n}',
  csharp: 'public class A\n{\n    public static void Main() => System.Console.WriteLine("hi");\n}',
  json: '{\n  "name": "x",\n  "n": [1, 2.5, true, null]\n}',
  yaml: 'name: x\nlist:\n  - one # a comment\n  - "two"',
  toml: '[package]\nname = "x"\nversion = "0.1.0" # a comment',
  shellscript: '#!/bin/sh\nset -eu\nfor f in *.txt; do\n  echo "$f"\ndone',
  sql: "SELECT id, name\nFROM users\nWHERE name LIKE 'a%' -- a comment\nORDER BY id;",
  css: '.code-view {\n  color: red; /* a comment */\n  margin: 0 auto;\n}',
  html: '<!doctype html>\n<p class="x">Hi <b>there</b></p>\n<script>const a = 1</script>',
  markdown: '# Title\n\nSome *text* and `code`.\n\n```ts\nconst a = 1\n```',
  diff: 'diff --git a/x b/x\n--- a/x\n+++ b/x\n@@ -1 +1 @@\n-old\n+new',
}

/** A `git diff` of an added, a deleted and a modified file. */
export const THREE_FILES = [
  'diff --git a/web/new.ts b/web/new.ts',
  'new file mode 100644',
  'index 0000000..e69de29',
  '--- /dev/null',
  '+++ b/web/new.ts',
  '@@ -0,0 +1,2 @@',
  '+export const a = 1',
  '+export const b = 2',
  'diff --git a/old.txt b/old.txt',
  'deleted file mode 100644',
  'index 1111111..0000000',
  '--- a/old.txt',
  '+++ /dev/null',
  '@@ -1 +0,0 @@',
  '-gone',
  'diff --git a/lib/mod.rs b/lib/mod.rs',
  'index 2222222..3333333 100644',
  '--- a/lib/mod.rs',
  '+++ b/lib/mod.rs',
  '@@ -1,3 +1,3 @@ fn main',
  ' fn main() {',
  '-    old();',
  '+    new();',
  ' }',
  '',
].join('\n')
