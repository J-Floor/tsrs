//! Port of `J-Floor/tsgolint`'s `unicorn_no_declarations_before_early_exit` tests (main + regression).

use std::path::Path;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

struct ValidSpec {
    code: &'static str,
    file_name: &'static str,
    options: Option<&'static str>,
    preserve_filename: bool,
}

struct InvalidSpec {
    code: &'static str,
    file_name: &'static str,
    options: Option<&'static str>,
    preserve_filename: bool,
    errors: &'static [(&'static str, usize, usize)],
}

const VALID_CASES: &[ValidSpec] = &[
    ValidSpec {
        code: "function foo(process, bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\tprocess.exit(1);\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (bar) {\n\t\ttry {\n\t\t\tprocess.exit(maybeThrow());\n\t\t} catch {\n\t\t\tcleanup();\n\t\t}\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "import process from 'node:process';\n\nfunction foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\tprocess.exit(1);\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tconsole.log(result);\n\tif (!bar) {\n\t\treturn;\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\treturn;\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tconst result = getResult();\n\tdoSomething();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tvar result = 1;\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tconst {result} = getResult();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "export const result = 1;\nif (!bar) {\n\tthrow new Error();\n}\nconsole.log(result);",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(items) {\n\tfor (const item of items) {\n\t\tconst result = 1;\n\t\tif (!item) {\n\t\t\tcontinue;\n\t\t} else {\n\t\t\tbreak;\n\t\t}\n\t\tconsole.log(result);\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(value) {\n\tswitch (value) {\n\t\tcase 1:\n\t\t\tconst result = 1;\n\t\t\tif (!bar) {\n\t\t\t\tbreak;\n\t\t\t}\n\t\t\tconsole.log(result);\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tusing result = getResult();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "async function foo(bar) {\n\tawait using result = getResult();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo() {\n\tconst result = getResult();\n\tif (!result) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tlet result;\n\tresult = getResult();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tconst result = getResult();\n\tif (!bar) {\n\t\treturn result;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tconst result = getResult();\n\tif (!bar) {\n\t\treturn;\n\t} else {\n\t\tconsole.log(result);\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\treturn;\n\t} else {\n\t\tthrow new Error();\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\treturn;\n\t} else {\n\t\tcleanup();\n\t\tthrow new Error();\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar, baz) {\n\tconst result = 1;\n\tif (!bar) {\n\t\treturn;\n\t} else if (baz) {\n\t\tthrow new Error();\n\t} else {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar: boolean) {\n\tconst result = getResult();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tlet value: typeof result;\n}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "declare const result: string;\nif (!bar) {\n\tthrow new Error();\n}\nconsole.log(result);",
        file_name: "file.ts",
        options: None,
        preserve_filename: true,
    },
    ValidSpec {
        code: "function foo(parts) {\n\tconst last = parts.pop();\n\tif (parts.length > 0) {\n\t\tthrow new Error();\n\t}\n\tconsole.log(last);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(parts) {\n\tconst first = parts.shift();\n\tif (parts.length === 0) {\n\t\treturn;\n\t}\n\tconsole.log(first);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(array) {\n\tconst first = array[0];\n\tif (array.shift()) {\n\t\treturn;\n\t}\n\tconsole.log(first);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(array, bar) {\n\tconst last = array.pop();\n\tif (bar) {\n\t\tthrow new Error(array.length);\n\t}\n\tconsole.log(last);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo() {\n\tlet count = 0;\n\tconst result = (count = getCount());\n\tif (count > 0) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(items) {\n\tlet index = 0;\n\tconst current = items[index++];\n\tif (index < items.length) {\n\t\treturn;\n\t}\n\tconsole.log(current);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(queue) {\n\tconst next = queue.dequeue();\n\tif (queue.isEmpty()) {\n\t\treturn;\n\t}\n\tconsole.log(next);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(array) {\n\tconst last = array?.pop();\n\tif (array.length > 0) {\n\t\treturn;\n\t}\n\tconsole.log(last);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(array) {\n\tconst first = array[0];\n\tif (array.shift() && array.length > 0) {\n\t\treturn;\n\t}\n\tconsole.log(first);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(queue) {\n\tfor (let index = 0; index < 10; index++) {\n\t\tconst item = queue.dequeue();\n\t\tif (queue.isEmpty()) {\n\t\t\tbreak;\n\t\t}\n\t\tprocess(item);\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(parts: string[]) {\n\tconst name = parts.pop() ?? 'default';\n\tif (parts.length > 0) {\n\t\tthrow new Error();\n\t}\n\treturn name;\n}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function Component(bar) {\n\tconst value = useMemo(() => compute(), []);\n\tif (!bar) {\n\t\treturn null;\n\t}\n\treturn value;\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function Component(bar) {\n\tconst reference = useRef(null);\n\tif (!bar) {\n\t\treturn null;\n\t}\n\treturn reference;\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function Component(bar) {\n\tconst value = React.useMemo(() => compute(), []);\n\tif (!bar) {\n\t\treturn null;\n\t}\n\treturn value;\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function Component(bar) {\n\tconst data = useData();\n\tif (!bar) {\n\t\treturn null;\n\t}\n\treturn data;\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function Component(bar) {\n\tconst value = use(promise);\n\tif (!bar) {\n\t\treturn null;\n\t}\n\treturn value;\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function Component(bar: boolean) {\n\tconst value = useMemo<number>(() => compute(), []);\n\tif (!bar) {\n\t\treturn null;\n\t}\n\treturn value;\n}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar, type) {\n\tconst result = 1;\n\tif (!bar) {\n\t\tswitch (type) {\n\t\t\tcase 'a':\n\t\t\t\tdoSomething();\n\t\t\t\tbreak;\n\t\t\tdefault:\n\t\t\t\treturn;\n\t\t}\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar, type) {\n\tconst result = 1;\n\tif (!bar) {\n\t\tswitch (type) {\n\t\t\tcase 'a':\n\t\t\t\treturn;\n\t\t}\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\ttry {\n\t\t\treturn getValue();\n\t\t} catch {}\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (bar) {\n\t\tdoSomething();\n\t} else {\n\t\tdoSomethingElse();\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\ttry {\n\t\t\tthrow new Error();\n\t\t} catch (error) {\n\t\t\tconsole.error(error);\n\t\t}\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\twhile (condition) {\n\t\t\tbreak;\n\t\t}\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\tconst inner = () => {\n\t\t\treturn;\n\t\t};\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar) {\n\treturn;\n\tconst result = 1;\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "async function foo(bar) {\n\tconst result = await getResult();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "async function foo(bar) {\n\tconst result = wrap(await getResult());\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "async function run(signal: AbortSignal) {\n\tconst result = await doSomethingAsynchronous();\n\tif (signal.aborted) {\n\t\treturn;\n\t}\n\tawait doSomethingElse(result);\n}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "async function foo(bar) {\n\tconst result = bar ? await a() : b();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function * foo(bar) {\n\tconst result = yield getResult();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function * foo(bar) {\n\tconst result = yield* getResults();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "async function foo(bar) {\n\tconst result = await getResult() as Result;\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "const result = await getResult();\nif (!bar) {\n\tthrow new Error();\n}\nconsole.log(result);",
        file_name: "react.tsx",
        options: None,
        preserve_filename: true,
    },
    ValidSpec {
        code: "function foo(bar, type) {\n\tconst result = 1;\n\tif (!bar) {\n\t\tswitch (type) {\n\t\t\tcase 'a':\n\t\t\t\treturn;\n\t\tdefault:\n\t\t\tbreak;\n\t\tcase process.exit(1):\n\t\t\t{}\n\t\t}\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function foo(bar: boolean) {\n\tconst result = getResult();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tlet value: typeof result.data.value;\n}",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function runOriginal() {\n\tconst value = 1;\n\tif (isReady()) {\n\t\treturn 'returned';\n\t}\n\treturn value;\n\tfunction isReady() {\n\t\treturn value > 0;\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function runOriginal() {\n\tconst value = 1;\n\tif (tag`x`) {\n\t\treturn 'returned';\n\t}\n\treturn value;\n\tfunction tag() {\n\t\treturn value > 0;\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function runOriginal(isReady) {\n\tconst value = 1;\n\tlog();\n\tif (isReady) {\n\t\treturn 'returned';\n\t}\n\treturn value;\n\tfunction log() {\n\t\tconsole.log(value);\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function runOriginal() {\n\tconst value = 1;\n\tif (new Checker().isReady) {\n\t\treturn 'returned';\n\t}\n\treturn value;\n\tfunction Checker() {\n\t\tthis.isReady = value > 0;\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function runOriginal() {\n\tconst value = 1;\n\tif (isReady()) {\n\t\treturn 'returned';\n\t}\n\treturn value;\n\tfunction isReady() {\n\t\treturn [1].some(item => item === value);\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function runOriginal(isReady) {\n\tconst value = 1;\n\tif (isReady) {\n\t\tlog();\n\t\treturn 'returned';\n\t}\n\treturn value;\n\tfunction log() {\n\t\tconsole.log(value);\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "class C {\n  static {\n    const x = 1;\n    if (Math.random()) throw new Error();\n    console.log(x);\n  }\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "const DEBUG = false;\nfunction f(a: boolean) {\n  const x = 1;\n  if (a) { if (DEBUG) return; }\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: true,
    },
    ValidSpec {
        code: "function f(a: boolean, n: number) {\n  const x = 1;\n  if (a) { do { if (n) continue; return; } while (n > 0); }\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function f(a: boolean) {\n  const x = 1;\n  if (a) { lbl: { if (Math.random()) break lbl; return; } }\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function f(a: boolean, k: number) {\n  const x = 1;\n  if (a) { switch (k) { case 1: console.log(k); case 2: return 1; } }\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function f(a: boolean) {\n  const x = 1;\n  if (a) { try { return g(); } catch { console.log(); } }\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function f(a: boolean) {\n  return;\n  {\n    const x = 1;\n    if (a) return;\n    console.log(x);\n  }\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
    ValidSpec {
        code: "function f(a: boolean, xs: number[]) {\n  const x = 1;\n  if (a) { while (true) { if (xs.length) break; } }\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
    },
];

const INVALID_CASES: &[InvalidSpec] = &[
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\tprocess.exit(1);\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = getResult();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = `result`;\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tconsole.log(bar);\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "const result = 1;\nif (!bar) {\n\tthrow new Error();\n}\nconsole.log(result);",
        file_name: "react.tsx",
        options: None,
        preserve_filename: true,
        errors: &[("no-declarations-before-early-exit", 1, 7)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) return;\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\tthrow new Error();\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tlet result;\n\tif (!bar) {\n\t\treturn;\n\t}\n\tresult = getResult();\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 6)],
    },
    InvalidSpec {
        code: "function foo(items) {\n\tfor (const item of items) {\n\t\tconst result = 1;\n\t\tif (!item) {\n\t\t\tbreak;\n\t\t}\n\t\tconsole.log(result);\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 3, 9)],
    },
    InvalidSpec {
        code: "function foo(items) {\n\tfor (const item of items) {\n\t\tconst result = 1;\n\t\tif (!item) {\n\t\t\tcontinue;\n\t\t}\n\t\tconsole.log(result);\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 3, 9)],
    },
    InvalidSpec {
        code: "function foo(value) {\n\tswitch (value) {\n\t\tcase 1: {\n\t\t\tconst result = 1;\n\t\t\tif (!bar) {\n\t\t\t\tbreak;\n\t\t\t}\n\t\t\tconsole.log(result);\n\t\t}\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 4, 10)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\tcleanup();\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (bar) {\n\t\tconsole.log(bar);\n\t} else {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1, other = 2;\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result, other);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[
            ("no-declarations-before-early-exit", 2, 8),
            ("no-declarations-before-early-exit", 2, 20),
        ],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = object.result;\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = new Result();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar, items) {\n\tconst result = [...items];\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar, object) {\n\tconst result = {...object};\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tlet source;\n\tconst result = source = 1;\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 3, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tlet index = 0;\n\tconst result = index++;\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 3, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\t// Keep this comment.\n\tconst result = 1;\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 3, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1; // Keep this comment.\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) return; // Keep this comment.\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\t// Keep this comment.\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\treturn;\n\t} else {\n\t\tconsole.log(bar);\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar, parts) {\n\tconst last = parts.pop();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(last);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(config) {\n\tconst name = config.name;\n\tif (config.enabled) {\n\t\treturn;\n\t}\n\tconsole.log(name);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(items) {\n\tconst result = 1;\n\tif (items.pop()) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(array) {\n\tconst a = array.pop(), b = 1;\n\tif (array.length > 0) {\n\t\treturn;\n\t}\n\tconsole.log(a, b);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 25)],
    },
    InvalidSpec {
        code: "function foo(array) {\n\tconst pop = () => array.pop();\n\tif (array.length > 0) {\n\t\treturn;\n\t}\n\tpop();\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst value = useless();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(value);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst value = React.compute();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(value);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar, type) {\n\tconst result = 1;\n\tif (!bar) {\n\t\tswitch (type) {\n\t\t\tcase 'a':\n\t\t\t\tthrow new Error('a');\n\t\t\tdefault:\n\t\t\t\tthrow new Error('unknown');\n\t\t}\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar, type) {\n\tconst result = 1;\n\tif (!bar) {\n\t\tswitch (type) {\n\t\t\tcase 'a':\n\t\t\t\tprocess.exit(1);\n\t\t\tdefault:\n\t\t\t\tprocess.exit(2);\n\t\t}\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\ttry {\n\t\t\treturn getValue();\n\t\t} finally {\n\t\t\tcleanup();\n\t\t}\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\twhile (true) {\n\t\t\tpoll();\n\t\t}\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar, type) {\n\tconst result = 1;\n\tif (bar) {\n\t\tdoSomething();\n\t} else {\n\t\tswitch (type) {\n\t\t\tcase 'a':\n\t\t\t\treturn;\n\t\t\tdefault:\n\t\t\t\tthrow new Error();\n\t\t}\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar, baz) {\n\tconst result = 1;\n\tif (!bar) {\n\t\tif (baz) {\n\t\t\treturn;\n\t\t} else {\n\t\t\tthrow new Error();\n\t\t}\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\ttry {\n\t\t\tthrow new Error('try');\n\t\t} catch {\n\t\t\tthrow new Error('catch');\n\t\t}\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function foo(bar) {\n\tconst result = 1;\n\tif (!bar) {\n\t\tdo {\n\t\t\tpoll();\n\t\t} while (true);\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "async function foo(bar) {\n\tconst result = async () => await getResult();\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function * foo(bar) {\n\tconst result = function * () { yield getResult(); };\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function * foo(bar) {\n\tconst result = function * () { yield * getResults(); };\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(result);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "async function foo(bar) {\n\tconst a = await getResult(), b = 1;\n\tif (!bar) {\n\t\treturn;\n\t}\n\tconsole.log(a, b);\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 31)],
    },
    InvalidSpec {
        code: "function runOriginal(isReady) {\n\tconst value = 1;\n\tif (isReady) {\n\t\treturn 'returned';\n\t}\n\treturn value;\n\tfunction log() {\n\t\tconsole.log(value);\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function runOriginal(isReady) {\n\tconst value = 1;\n\tlog();\n\tif (isReady) {\n\t\treturn 'returned';\n\t}\n\treturn value;\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function runOriginal(items, input) {\n\tconst value = 1;\n\tif (!isValid(input)) {\n\t\treturn;\n\t}\n\titems.forEach(item => use(item, value));\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "function runOriginal(isReady) {\n\tconst value = 1;\n\tif (isReady) {\n\t\treturn 'returned';\n\t}\n\tlog();\n\tfunction log() {\n\t\tconsole.log(value);\n\t}\n}",
        file_name: "react.tsx",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 8)],
    },
    InvalidSpec {
        code: "const DEBUG = true;\nfunction f(a: boolean) {\n  const x = 1;\n  if (a) { if (DEBUG) return; }\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: true,
        errors: &[("no-declarations-before-early-exit", 3, 9)],
    },
    InvalidSpec {
        code: "function f(a: boolean, n: number) {\n  const x = 1;\n  if (a) { do { return; } while (n > 0); }\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 9)],
    },
    InvalidSpec {
        code: "const x = 1;\nif (Math.random()) throw new Error();\nexport {x};\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 1, 7)],
    },
    InvalidSpec {
        code: "function f(a: boolean) {\n  const x = 1;\n  if (a) { for (; true; ) { console.log(); } }\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 9)],
    },
    InvalidSpec {
        code: "function f(a: boolean) {\n  const x = 1;\n  if (a) { if (false) { console.log(); } else { return; } }\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 9)],
    },
    InvalidSpec {
        code: "function f(a: boolean) {\n  const x = 1;\n  if (a) { lbl: { return; } }\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 9)],
    },
    InvalidSpec {
        code: "function f(a: {size(): number}, b: {size: number}) {\n  const x = a.size();\n  if (b.size) return;\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 9)],
    },
    InvalidSpec {
        code: "function f(a: boolean) {\n  const x = 1;\n  if (a) { if (true) return; }\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 9)],
    },
    InvalidSpec {
        code: "function f(a: boolean, k: number) {\n  const x = 1;\n  if (a) { switch (k) { case 1: console.log(k); case 2: return 1; default: return 2; } }\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 9)],
    },
    InvalidSpec {
        code: "function f(a: boolean) {\n  const x = 1;\n  if (a) { try { return 1; } catch { console.log(); } }\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 9)],
    },
    InvalidSpec {
        code: "function f(a: boolean, xs: number[]) {\n  const x = 1;\n  if (a) { while (true) { for (const y of xs) { if (y) break; } } }\n  return x;\n}\n",
        file_name: "file.ts",
        options: None,
        preserve_filename: false,
        errors: &[("no-declarations-before-early-exit", 2, 9)],
    },
];

#[test]
fn unicorn_no_declarations_before_early_exit_matches_go_tests() {
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");
    let valid: Vec<ValidCase> = VALID_CASES
        .iter()
        .map(|spec| {
            let mut case = ValidCase::new(spec.code, spec.file_name);
            if let Some(options) = spec.options {
                case = case.with_options(options);
            }
            if spec.preserve_filename {
                case = case.preserve_filename();
            }
            case
        })
        .collect();
    let invalid: Vec<InvalidCase> = INVALID_CASES
        .iter()
        .map(|spec| {
            let errors = spec
                .errors
                .iter()
                .map(|&(id, line, col)| ExpectedError::at(id, line, col))
                .collect();
            let mut case = InvalidCase::new(spec.code, spec.file_name, errors);
            if let Some(options) = spec.options {
                case = case.with_options(options);
            }
            if spec.preserve_filename {
                case = case.preserve_filename();
            }
            case
        })
        .collect();
    run_rule_tester(&fixture_dir, "unicorn-no-declarations-before-early-exit", &valid, &invalid);
}
