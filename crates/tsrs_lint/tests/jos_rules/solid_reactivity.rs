//! Port of `J-Floor/tsgolint`'s
//! `internal/rules/solid_reactivity/solid_reactivity_test.go` and
//! `internal/rules/solid_reactivity/solid_reactivity_regression_test.go`.

use std::path::Path;
use std::sync::{Mutex, MutexGuard, PoisonError};

use tsrs_lint::jos_rules::solid_reactivity::set_bare_names_for_testing;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

static BARE_NAMES_LOCK: Mutex<()> = Mutex::new(());

struct BareNamesGuard {
    _lock: MutexGuard<'static, ()>,
}

impl BareNamesGuard {
    fn enter(enabled: bool) -> Self {
        let lock = BARE_NAMES_LOCK.lock().unwrap_or_else(PoisonError::into_inner);
        set_bare_names_for_testing(enabled);
        Self { _lock: lock }
    }
}

impl Drop for BareNamesGuard {
    fn drop(&mut self) {
        set_bare_names_for_testing(false);
    }
}

fn err_line(message_id: &'static str, line: usize) -> ExpectedError {
    ExpectedError { message_id, line: Some(line), column: None }
}

fn module_valid(code: &str) -> ValidCase {
    ValidCase::new(format!("{code}\nexport {{}};"), "react.tsx")
}

fn module_invalid(code: &str, errors: Vec<ExpectedError>) -> InvalidCase {
    InvalidCase::new(format!("{code}\nexport {{}};"), "react.tsx", errors)
}

#[test]
fn solid_reactivity_matches_go_tests() {
    let _guard = BareNamesGuard::enter(true);
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");

    let valid = vec![
        module_valid("function MyComponent(props) {\n      return <div>Hello {props.name}</div>;\n    }\n    let el = <MyComponent name=\"Solid\" />;"),
        module_valid("const [first, setFirst] = createSignal(\"JSON\");\n    const [last, setLast] = createSignal(\"Bourne\");\n    createEffect(() => console.log(`${first()} ${last()}`));"),
        module_valid("let Component = props => {\n      return <div>{props.value || \"default\"}</div>;\n    };"),
        module_valid("let Component = props => {\n      const value = () => props.value || \"default\";\n      return <div>{value()}</div>;\n    };"),
        module_valid("let Component = props => {\n      const value = createMemo(() => props.value || \"default\");\n      return <div>{value()}</div>;\n    };"),
        module_valid("let Component = _props => {\n      const props = mergeProps({ value: \"default\" }, _props);\n      return <div>{props.value}</div>;\n    };"),
        module_valid("let Component = _props => {\n      const [foo, bar, baz] = splitProps(_props, [\"foo\"], [\"bar\"]);\n      return <div>{foo.foo} {bar.bar} {baz.baz}</div>;\n    }"),
        module_valid("let Component = () => {\n      const [a, setA] = createSignal(1);\n      const [b, setB] = createSignal(1);\n      createEffect(() => {\n        console.log(a(), untrack(b));\n      });\n    }"),
        module_valid("function Component(props) {\n      const [value, setValue] = createSignal();\n      return <div class={props.class}>{value()}</div>;\n    }"),
        module_valid("function Component(props) {\n      const [value, setValue] = createSignal();\n      createEffect(() => console.log(value()));\n      return <div class={props.class}>{value()}</div>;\n    }"),
        module_valid("const [value, setValue] = createSignal();\n    on(value, () => console.log('hello'));"),
        module_valid("const [value, setValue] = createSignal();\n    on([value], () => console.log('hello'));"),
        module_valid("function Component(props) {\n      return <div {...props} />;\n    }"),
        module_valid("function Component(props) {\n      return <div {...props.nestedProps} />;\n    }"),
        module_valid("function Component() {\n      const [signal, setSignal] = createSignal({});\n      return <div {...signal()} />;\n    }"),
        module_valid("let c = () => {\n      const [signal] = createSignal();\n      const d = () => {\n        function e() { // <-- e becomes a derived signal\n          signal();\n        }\n      } // <-- d never uses it\n      d(); // <-- this is fine\n    };"),
        module_valid("const [signal] = createSignal();\n    createEffect(() => console.log(signal()));"),
        module_valid("const [signal] = createSignal();\n    const memo = createMemo(() => signal());"),
        module_valid("const el = <button onClick={() => toggleShow(!show())}>\n      {show() ? \"Hide\" : \"Show\"}\n    </button>"),
        module_valid("const [count] = createSignal();\n    createEffect(() => {\n      (() => count())()\n    })"),
        module_valid("const [count] = createSignal();\n    const el = <div>{(() => count())()}</div>"),
        module_valid("const [count, setCount] = createSignal();\n    const el = <button type=\"button\" onClick={() => setCount(count() + 1)}>Increment</button>;"),
        module_valid("const el = <div />"),
        module_valid("const [signal] = createSignal();\n    createEffect(() => {\n      const owner = getOwner();\n      runWithOwner(owner, () => console.log(signal()));\n    });"),
        module_valid("const [signal] = createSignal();\n    createEffect(() => {\n      runWithOwner(undefined, () => console.log(signal()));\n    });"),
        module_valid("const [signal] = createSignal();\n    createEffect(() => {\n      [1, 2].forEach(() => console.log(signal()));\n    });"),
        module_valid("function Component(props) {\n      createEffect(() => {\n        [1, 2].forEach(() => console.log(props.foo));\n      });\n      return <div />;\n    }"),
        module_valid("function Component(bleargh /* doesn't match props regex */) {\n      createEffect(() => {\n        [1, 2].forEach(() => console.log(bleargh.foo));\n      });\n      return <div />;\n    }"),
        module_valid("const [signal] = createSignal(5);\n    setTimeout(() => console.log(signal()), 500);\n    setInterval(() => console.log(signal()), 600);\n    setImmediate(() => console.log(signal()));\n    requestAnimationFrame(() => console.log(signal()));\n    requestIdleCallback(() => console.log(signal()));"),
        module_valid("const [signal] = createSignal(5);\n    new IntersectionObserver(() => console.log(signal()));\n    new MutationObserver(() => console.log(signal()));\n    new PerformanceObserver(() => console.log(signal()));\n    new ReportingObserver(() => console.log(signal()));\n    new ResizeObserver(() => console.log(signal()));"),
        module_valid("const [photos, setPhotos] = createSignal([]);\n    onMount(async () => {\n      const res = await fetch(\"https://jsonplaceholder.typicode.com/photos?_limit=20\");\n      setPhotos(await res.json());\n    });"),
        module_valid("const [a, setA] = createSignal(1);\n    const [b] = createSignal(2);\n    on(b, async () => { await delay(1000); setA(a() + 1) });"),
        module_valid("const Component = (props) => {\n      const localRef = () => props.ref;\n      const composedRef1 = useComposedRefs(localRef);\n      const composedRef2 = useComposedRefs(() => props.ref);\n      const composedRef3 = createComposedRefs(localRef);\n    }"),
        module_valid("function createFoo(v) {}\n    const [bar, setBar] = createSignal();\n    createFoo({ onBar: () => bar() });"),
        module_valid("function createFoo(v) {}\n    const [bar, setBar] = createSignal();\n    createFoo({ onBar() { bar() } });"),
        module_valid("function createFoo(v) {}\n    const [bar, setBar] = createSignal();\n    createFoo(bar);"),
        module_valid("function createFoo(v) {}\n    const [bar, setBar] = createSignal();\n    createFoo([bar]);"),
        module_valid("function createFoo(v) {}\n      const [bar, setBar] = createSignal();\n      createFoo({ onBar: () => bar() } as object);"),
        module_valid("const [bar, setBar] = createSignal();\n    X.createFoo(() => bar());"),
        module_valid("const [bar, setBar] = createSignal();\n    X . Y\n. createFoo(() => bar());"),
        module_valid("function customQuery(v) {}\n      const [signal, setSignal] = createSignal();\n      customQuery(() => signal());").with_options("{\"customReactiveFunctions\":[\"customQuery\"]}"),
        module_valid("function watchQuery(v) {}\n      const [signal, setSignal] = createSignal();\n      watchQuery(() => signal());").with_options("{\"customReactiveFunctions\":[\"watch*\"]}"),
        module_valid("function watchQuery(v) {}\n      const [signal, setSignal] = createSignal();\n      watchQuery(() => signal());").with_options("{\"customReactiveFunctions\":[\"/^watch[A-Z]/\"]}"),
        module_valid("function Component(props) {\n      const value = createMemo(() => {\n        const { item } = props;\n        return item;\n      });\n      return <div>{value()}</div>;\n    }"),
        module_valid("function Component(props) {\n      createEffect(() => {\n        const { onChange } = props;\n        onChange();\n      });\n      return <div />;\n    }"),
        module_valid("const [data] = createResource(async () => {\n      const res = await fetch(\"/api\");\n      return res.json();\n    });"),
        module_valid("const [data] = createResource(async () => {\n      const res = await fetch(\"/api\");\n      return res.json();\n    }, { initialValue: [] });"),
        module_valid("function Component(props) {\n      const [data] = createResource(() => props.id, async (id) => {\n        const res = await fetch(\"/api/\" + id);\n        return res.json();\n      });\n      return <div>{data()}</div>;\n    }"),
        module_valid("function Component() {\n      const [count, setCount] = createSignal(0);\n      window.setTimeout(() => console.log(count()), 500);\n      globalThis.setInterval(() => console.log(count()), 500);\n      return <div />;\n    }"),
        module_valid("function Saver(props) {\n      const commit = () => props.onSaved && props.onSaved();\n      const saveThen = () => {\n        save().then(() => commit());\n      };\n      const saveCatch = () => {\n        save().catch(() => commit());\n      };\n      const saveFinally = () => {\n        save().finally(() => commit());\n      };\n      return <>\n        <button onClick={saveThen}>then</button>\n        <button onClick={saveCatch}>catch</button>\n        <button onClick={saveFinally}>finally</button>\n      </>;\n    }"),
        module_valid("function Component(props) {\n      const commit = () => props.onDone && props.onDone();\n      const start = () => {\n        load().then(commit, commit);\n      };\n      return <button onClick={start} />;\n    }"),
        module_valid("function Draggable(props) {\n      const options = createMemo(() => ({\n        onDrag: props.onDrag ? (e) => props.onDrag(e) : undefined,\n        onDragEnd: props.onDragEnd && ((e) => props.onDragEnd(e)),\n        onDragStart: (e) => props.onDragStart(e),\n      }));\n      return <div data-draggable={!!options().onDrag} />;\n    }"),
        module_valid("function Component(props) {\n      const [dynamic, setDynamic] = createSignal({});\n      const merged = mergeProps({ start: 0 }, () => ({ end: props.end, ...dynamic() }));\n      return <div>{merged.end}</div>;\n    }"),
        module_valid("const [count, setCount] = createSignal(0);\n    const double = createMemo(() => count() * 2);\n    createCounter(double);"),
        module_valid("function createDouble(count) {\n      return createMemo(() => count() * 2);\n    }"),
        module_valid("const wrap = (fn) => createMemo(fn);"),
        module_valid("function Component(props) {\n      createEffect(() => {\n        doSomething(() => props.toggle);\n      });\n      return <div />;\n    }"),
        module_valid("const [signal, setSignal] = createSignal(1);\n    const element = document.getElementById(\"id\");\n    element.addEventListener(\"click\", () => {\n      console.log(signal());\n    }, { once: true });"),
        module_valid("const {0: signal, 1: setSignal} = createSignal(1);\n    const element = document.getElementById(\"id\");\n    element.onclick = () => {\n      console.log(signal());\n    };"),
        module_valid("const {'0': signal, '1': setSignal} = createSignal(1);\n    const element = document.getElementById(\"id\");\n    element.onclick = () => {\n      console.log(signal());\n    };"),
        module_valid("const [signal, setSignal] = createSignal(1);\n    const element = document.getElementById(\"id\");\n    element.onclick = () => {\n      console.log(signal());\n    };"),
        module_valid("function Component() {\n      const [signal, setSignal] = createSignal(1);\n      return <div onClick={() => console.log(signal())} />;\n    }"),
        module_valid("function Component() {\n      const [signal, setSignal] = createSignal(1);\n      const handler = () => console.log(signal());\n      return <div onClick={handler} />;\n    }"),
        module_valid("function Component() {\n      const [signal, setSignal] = createSignal(1);\n      return <div onClick={signal} />;\n    }"),
        module_valid("function Component() {\n      const [signal, setSignal] = createSignal(1);\n      return <div on:click={() => console.log(signal())} />;\n    }"),
        module_valid("function Component(props) {\n      return <div onClick={e => props.onClick(e)} />;\n    }"),
        module_valid("const Parent = props => {\n      return <Child onClick={props.onClick} />;\n    }"),
        module_valid("const Parent = props => {\n      return <Child onClick={e => props.onClick(e)} />;\n    }"),
        module_valid("const Component = props => {\n      const [signal] = createSignal();\n      return <SomeContext.Provider value={signal}>{props.children}</SomeContext.Provider>;\n    }"),
        module_valid("function Component(props) {\n      const [count, setCount] = useSignal(props.initialCount);\n      return <div>{count()}</div>;\n    }"),
        module_valid("function Component(props) {\n      const {0: count, 1: setCount} = useSignal(props.initialCount);\n      return <div>{count()}</div>;\n    }"),
        module_valid("function Component(props) {\n      const [count, setCount] = useSignal(props.defaultCount);\n      return <div>{count()}</div>;\n    }"),
        module_valid("const [state, setState] = createStore({\n      firstName: 'Will',\n      lastName: 'Smith',\n      get fullName() {\n        return state.firstName + \" \" + state.lastName;\n      }\n    });"),
        module_valid("const {0: state, 1: setState} = createStore({\n      firstName: 'Will',\n      lastName: 'Smith',\n      get fullName() {\n        return state.firstName + \" \" + state.lastName;\n      }\n    });"),
        module_valid("const [signal] = createSignal(5);\n    untrack(() => {\n      console.log(signal());\n    });"),
        module_valid("const [value, setValue] = createSignal();\n    untrack(async () => {\n      const result = await loadData();\n      setValue(result);\n      console.log(value());\n    });"),
        module_valid("class UIStore {\n      constructor() {\n        const [state, setState] = createStore({ init: false });\n        this.state = state;\n        this.setState = setState;\n      }\n    }"),
        module_valid("const Component = () => {\n      const [state, setState] = makePersisted(createSignal(false));\n      return <div onClick={() => setState(!state())}>{String(state())}</div>;\n    };"),
        module_valid("registerSignal(makePersisted(createSignal(false)));"),
        module_valid("function notAComponent(something) {\n      console.log(something.a);\n      return <div />;\n    }"),
        module_valid("css`color: ${props => props.color}`;"),
        module_valid("html`<div>${props => props.name}</div>`;"),
        module_valid("styled.css`color: ${props => props.color};`"),
        module_valid("function Component() {\n      let canvas;\n      return <canvas ref={canvas} />;\n    }"),
        module_valid("function Component() {\n      let canvas;\n      return (\n        <canvas ref={c => {\n          canvas = c;\n        }} />\n      );\n    }"),
        module_valid("function Component() {\n      const [index] = createSignal(0);\n      let canvas;\n      return (\n        <canvas ref={c => {\n          index();\n          canvas = c;\n        }} />\n      );\n    }"),
        module_valid("function Component() {\n      const [canvas, setCanvas] = createSignal();\n      return <canvas ref={c => setCanvas(c)} />;\n    }"),
        module_valid("function createCustomStore() {\n      const [store, updateStore] = createStore({});\n\n      return mapArray(\n        // the first argument to mapArray is a tracked scope\n        () => store.path.to.field,\n        (item) => ({})\n      );\n    }"),
        module_valid("function createCustomStore() {\n      const [store, updateStore] = createStore({});\n\n      return indexArray(\n        // the first argument to mapArray is a tracked scope\n        () => store.path.to.field,\n        (item) => ({})\n      );\n    }"),
        module_valid("const m = createMemo(() => 5) as Accessor<number>;"),
        module_valid("const m = createMemo(() => 5)!;"),
        module_valid("const m = createMemo(() => 5)! as Accessor<number>;"),
        module_valid("const m = createMemo(() => 5) satisfies Accessor<number>;"),
        module_valid("const [s] = createSignal('a' as string)"),
        module_valid("createFoo('a' as string)"),
        module_valid("function Component(props) {\n      return (\n        <div>{() => {\n          console.log('hello');\n          return props.greeting;\n        }}</div>\n      );\n    }"),
        module_valid("const [signal, setSignal] = createSignal();\n    let el = <Child foo={() => signal()}></Child>"),
        module_valid("function Component(props) {\n      const value = props.staticValue;\n    }"),
        module_valid("function Component() {\n      const staticValue = () => props.value;\n      const value = staticValue();\n    }"),
        module_valid("function Component(props) {\n      const count$ = observable(() => props.count);\n      return <div />;\n    }"),
        module_valid("const [signal, setSignal] = createSignal(0);\n    const value$ = observable(signal);"),
        module_valid("let someHook;\n    function Component(props) {\n      return <div use:someHook={() => props.count} />;\n    }"),
        module_valid("function formObjectDispatch(formObject, action) {\n      const { field } = action.payload;\n      formObject.findIndex((props) => props.field === field);\n      formObject.findIndex((props) => props.field === field);\n    }"),
        module_valid("function Component() {\n      const [todos, setTodos] = createStore([]);\n      const selected = createProjection(draft => {\n        draft.count = todos.length;\n      });\n      createEffect(() => console.log(selected.count));\n    }"),
        module_valid("function Component(props) {\n      const [name, setName] = createOptimistic(() => props.name);\n      return <div>{name()}</div>;\n    }"),
        module_valid("function Component() {\n      const [state, setState] = createOptimisticStore({ items: [] });\n      return <div>{state.items.length}</div>;\n    }"),
        module_valid("let Component = _props => {\n      const props = merge({ value: \"default\" }, _props);\n      return <div>{props.value}</div>;\n    };"),
        module_valid("let Component = props => {\n      const rest = omit(props, \"value\");\n      return <div>{rest.other}</div>;\n    };"),
        module_valid("const [count, setCount] = createSignal(0);\n    const [double, setDouble] = createSignal(() => count() * 2);\n    createEffect(() => console.log(double()));"),
        module_valid("function Component(props) {\n      const [derived, setDerived] = createStore(draft => {\n        draft.name = props.name;\n      });\n      return <div>{derived.name}</div>;\n    }"),
        module_valid("const [id, setId] = createSignal(1);\n    const user = createMemo(async () => {\n      const response = await fetch(`/api/users/${id()}`);\n      return response.json();\n    });"),
        module_valid("const [id, setId] = createSignal(1);\n    const [format, setFormat] = createSignal(\"json\");\n    const user = createMemo(async () => {\n      const fmt = format();\n      const response = await fetch(\"/api/users/\" + id());\n      return fmt === \"json\" ? response.json() : response.text();\n    });"),
        module_valid("const [count, setCount] = createSignal(0);\n    const el = <button onClick={async () => {\n      await save();\n      console.log(count());\n    }} />;"),
        module_valid("function Component(props) {\n      const save = action(function* () {\n        yield api.save();\n        console.log(props.value);\n      });\n      return <button onClick={save}>Save</button>;\n    }"),
        module_valid("const [count, setCount] = createSignal(0);\n    createEffect(() => count(), (value) => {\n      console.log(value);\n    });"),
        module_valid("function Component(props) {\n      const pending = isPending(() => props.user);\n      return <div>{latest(() => props.user.name)}</div>;\n    }"),
        module_valid("function Component() {\n      const [count, setCount] = createSignal(0);\n      onSettled(() => {\n        console.log(count());\n      });\n    }"),
        module_valid("function Component() {\n      const [count, setCount] = createSignal(0);\n      createEffect(() => {\n        flush(() => console.log(count()));\n      });\n    }"),
        module_valid("import { createSignal } from \"solid-js\";\n    import { dynamic } from \"@solidjs/web\";\n    function Component() {\n      const [count, setCount] = createSignal(0);\n      const Test = dynamic(() => test(count()));\n      return <Test />;\n    }"),
        module_valid("import { createSignal } from \"solid-js\";\n    import { dynamic } from \"@solidjs/web\";\n    function Component() {\n      const [count, setCount] = createSignal(0);\n      const Test = dynamic(async () => test(count()));\n      return <Test />;\n    }"),
        module_valid("import { createSignal } from \"solid-js\";\n    import { dynamicComponent } from \"@solidjs/web\";\n    function Component(props) {\n      const [count, setCount] = createSignal(0);\n      const Test = dynamicComponent(() => test(count(), props.view));\n      return <Test />;\n    }"),
        module_valid("import { createSignal } from \"solid-js\";\n    import { dynamicComponent as choose } from \"@solidjs/web\";\n    function Component() {\n      const [count, setCount] = createSignal(0);\n      const Test = choose(() => test(count()));\n      return <Test />;\n    }"),
        module_valid("import { createSignal } from \"solid-js\";\n    import { dynamicComponent } from \"@solidjs/web\";\n    function Component(props) {\n      const [count, setCount] = createSignal(0);\n      const Test = dynamicComponent(async () => {\n        const value = count();\n        const view = props.view;\n        await tick();\n        return test(value, view);\n      });\n      return <Test />;\n    }"),
        module_valid("import { createDeferred, createSignal } from \"solid-js\";\n    function Component() {\n      const [id] = createSignal(1);\n      const deferred = createDeferred(async () => (await fetch(`/x/${id()}`)).text());\n      return <p>{deferred()}</p>;\n    }"),
        module_valid("import { createSignal, until } from \"solid-js\";\n    function Component() {\n      const [count] = createSignal(0);\n      const ready = until(() => count() > 3);\n      ready.then(() => console.log(\"ready\"));\n      return <p>{count()}</p>;\n    }"),
        module_valid("import { createSignal, onFlush } from \"solid-js\";\n    function Component() {\n      const [count] = createSignal(0);\n      onFlush(() => {\n        document.title = String(count());\n      });\n      return <p>{count()}</p>;\n    }"),
        module_valid("// Requires settings.solid.moduleSources: [\"my-solid-renderer\"].\n      import { createSignal } from \"solid-js\";\n      import { dynamicComponent } from \"my-solid-renderer\";\n      function Component() {\n        const [count, setCount] = createSignal(0);\n        const Test = dynamicComponent(() => test(count()));\n        return <Test />;\n      }").with_options("{\"moduleSources\":[\"my-solid-renderer\"]}"),
        module_valid("const [count, setCount] = createSignal(5);\n    const items = repeat(() => count(), (index) => index * 2);"),
        module_valid("function Component(props) {\n      const save = action(async () => {\n        await postData(props.data);\n      });\n      return <button onClick={save}>Save</button>;\n    }"),
        module_valid("function Component(props) {\n      return (\n        <For each={props.items} keyed={false}>\n          {(item, index) => <div data-index={index}>{item()}</div>}\n        </For>\n      );\n    }"),
        module_valid("function Component(props) {\n      return (\n        <For each={props.items} keyed={item => item.id}>\n          {(item, index) => <div data-index={index()}>{item().name}</div>}\n        </For>\n      );\n    }"),
        module_valid("function Component(props) {\n      return (\n        <For each={props.items} keyed>\n          {(item, index) => <div data-index={index()}>{item.name}</div>}\n        </For>\n      );\n    }"),
        module_valid("const [items, setItems] = createSignal([]);\n    function useCartTotal() {\n      return () => items().reduce((sum, item) => sum + item.price, 0);\n    }"),
        module_valid("const [count, setCount] = createSignal(0);\n    const useDouble = () => () => count() * 2;"),
        module_valid("const [count, setCount] = createSignal(0);\n    function useCounter() {\n      return function current() { return count(); };\n    }"),
        module_valid("const [items, setItems] = createSignal([]);\n    function useTotal() {\n      const initialItems = items();\n      return () => initialItems.length;\n    }"),
        module_valid("const [items, setItems] = createSignal([]);\n    function useTotal() {\n      const list = items();\n      console.log(list);\n      return () => items().length;\n    }"),
        module_valid("const ITEMS = [\"alpha\", \"beta\", \"gamma\"];\n    function Filtered() {\n      const [query, setQuery] = createSignal(\"\");\n      const matches = createMemo(() => {\n        const q = query().toUpperCase();\n        return ITEMS.filter((item) => item.toUpperCase().includes(q));\n      });\n      return <div>{matches().length}</div>;\n    }"),
        module_valid("const ITEMS = [\"alpha\", \"beta\"];\n    function Component() {\n      const [query, setQuery] = createSignal(\"\");\n      createEffect(() => {\n        const q = query();\n        console.log(ITEMS.some((item) => item === q));\n      });\n      return <div />;\n    }"),
        module_valid("const [count, setCount] = createSignal(0);\n    function useLabel() {\n      const value = count();\n      return (() => \"count: \" + value)();\n    }"),
        module_valid("import { createMemo, createSignal } from \"solid-js\";\n    const [n] = createSignal(1);\n    const block = createMemo(() => {\n      const total = n();\n      const share = (v) => v / total;\n      return share(2);\n    });"),
        module_valid("import { createMemo, createSignal } from \"solid-js\";\n    const [n] = createSignal(1);\n    const fromLength = createMemo(() => Array.from({ length: 3 }, (_, i) => i * n()));"),
        module_valid("import { createMemo, createSignal } from \"solid-js\";\n    const [n] = createSignal(1);\n    const items = [1, 2, 3];\n    const scaled = createMemo(() => {\n      const total = n();\n      const scale = (v) => v * total;\n      return items.map(scale);\n    });"),
    ];

    let invalid = vec![
        module_invalid("\n      const Component = () => {\n        const [signal] = createSignal(5);\n        console.log(signal());\n        return null;\n      }", vec![err_line("untrackedReactive", 4)]),
        module_invalid("\n      const Component = () => {\n        const [signal] = createSignal(5);\n        console.log(signal());\n        return <div>{signal()}</div>\n      }", vec![err_line("untrackedReactive", 4)]),
        module_invalid("\n      const Component = props => {\n        const value = props.value;\n        return <div>{value()}</div>;\n      }", vec![ExpectedError::id("untrackedReactive")]),
        module_invalid("\n      import { createSignal } from \"my-solid-renderer\";\n      const Component = () => {\n        const [count] = createSignal(0);\n        const doubled = count() * 2;\n        return <div>{doubled}</div>;\n      };", vec![ExpectedError::id("untrackedReactive")]).with_options("{\"moduleSources\":[\"my-solid-renderer\"]}"),
        module_invalid("\n      const Component = props => {\n        const { value: valueProp } = props;\n        const value = createMemo(() => valueProp || \"default\");\n        return <div>{value()}</div>;\n      };", vec![ExpectedError::at("untrackedReactive", 3, 38)]),
        module_invalid("\n      const Component = props => {\n        const valueProp = props.value;\n        const value = createMemo(() => valueProp || \"default\");\n        return <div>{value()}</div>;\n      };", vec![ExpectedError::id("untrackedReactive")]),
        module_invalid("\n      const Component = props => {\n        const [value] = createSignal(props.value);\n      }", vec![ExpectedError::id("untrackedReactive")]),
        module_invalid("\n      const Component = props => {\n        const derived = () => props.value;\n        const oops = derived();\n        return <div>{oops}</div>;\n      }", vec![ExpectedError::id("untrackedReactive")]),
        module_invalid("\n      function Component(something) {\n        console.log(something.a);\n        return <div />;\n      }", vec![ExpectedError::id("untrackedReactive")]),
        module_invalid("\n      const Component = () => {\n        const [signal] = createSignal();\n        const d = () => { // <-- d becomes a derived signal\n          signal();\n        }\n        d(); // not ok\n      }", vec![ExpectedError::id("untrackedReactive")]),
        module_invalid("\n      const Component = () => {\n        const [signal] = createSignal();\n        function d() { // <-- d becomes a derived signal\n          signal();\n        }\n        d(); // not ok\n      }", vec![ExpectedError::id("untrackedReactive")]),
        module_invalid("\n      const Component = () => {\n        const [signal] = createSignal();\n        const d = () => { // <-- d becomes a derived signal\n          const e = () => { // <-- e becomes a derived signal\n            signal();\n          }\n          e();\n        }\n        d(); // not ok\n      }", vec![ExpectedError::id("untrackedReactive")]),
        module_invalid("\n      const Component = () => {\n        const [signal1] = createSignal();\n        const d = () => { // <-- d becomes a derived signal\n          const [signal2] = createSignal();\n          const e = () => { // <-- e becomes a derived signal\n            signal1();\n            signal2();\n          }\n          e(); // not ok, signal2 is in scope\n        }\n      }", vec![ExpectedError::id("untrackedReactive")]),
        module_invalid("\n      const Component = () => {\n        const [signal] = createSignal();\n        const foo = () => { // foo becomes a derived signal\n          signal();\n        }\n        const bar = () => { // bar becomes a derived signal\n          foo();\n        }\n        bar(); // not ok\n      }", vec![ExpectedError::id("untrackedReactive")]),
        module_invalid("\n      const Component = () => {\n        createSignal();\n      }", vec![ExpectedError::id("shouldDestructure")]),
        module_invalid("\n      const Component = () => {\n        const [, setSignal] = createSignal();\n      }", vec![ExpectedError::id("shouldDestructure")]),
        module_invalid("\n      const Component = () => {\n        const {2: signal, 3: setSignal} = createSignal();\n      }", vec![ExpectedError::id("shouldDestructure")]),
        module_invalid("\n      const Component = () => {\n        createMemo(() => 5);\n      }", vec![ExpectedError::id("shouldAssign")]),
        module_invalid("\n      const Component = () => {\n        const [signal] = createSignal();\n        return <div>{signal}</div>\n      }", vec![err_line("badSignal", 4)]),
        module_invalid("\n      const Component = () => {\n        const memo = createMemo(() => 5);\n        return <div>{memo}</div>\n      }", vec![err_line("badSignal", 4)]),
        module_invalid("\n      const Component = () => {\n        const [signal] = createSignal();\n        return <button type={signal}>Button</button>\n      }", vec![err_line("badSignal", 4)]),
        module_invalid("\n      const Component = () => {\n        const [signal] = createSignal(\"world\");\n        const memo = createMemo(() => \"hello \" + signal)\n      }", vec![err_line("badSignal", 4)]),
        module_invalid("\n      const Component = () => {\n        const [signal] = createSignal(\"world\");\n        const memo = createMemo(() => `hello ${signal}`)\n      }", vec![err_line("badSignal", 4)]),
        module_invalid("\n      const Component = () => {\n        const [signal] = createSignal(5);\n        const memo = createMemo(() => -signal)\n      }", vec![err_line("badSignal", 4)]),
        module_invalid("\n      const Component = (props) => {\n        const [signal] = createSignal(5);\n        const memo = createMemo(() => props.array[signal])\n      }", vec![err_line("badSignal", 4)]),
        module_invalid("\n      const Component = props => {\n        return <div onClick={props.onClick} />;\n      }", vec![err_line("expectedFunctionGotExpression", 3)]),
        module_invalid("\n      const Component = props => {\n        createEffect(props.theEffect);\n      }", vec![err_line("expectedFunctionGotExpression", 3)]),
        module_invalid("\n      const Component = props => {\n        return <SomeContext.Provider value={props.value}>{props.children}</SomeContext.Provider>;\n      }", vec![ExpectedError::id("providerValue")]),
        module_invalid("\n      const Component = props => {\n        return <SomeProvider value={props.value}>{props.children}</SomeProvider>;\n      }", vec![ExpectedError::id("providerValue")]),
        module_invalid("\n      const Component = props => {\n        const [signal] = createSignal();\n        return <SomeContext.Provider value={signal()} someOtherProp={props.foo}>{props.children}</SomeContext.Provider>;\n      }", vec![ExpectedError::id("providerValue")]),
        module_invalid("\n      const MyContext = createContext();\n      const Component = props => {\n        return <MyContext value={props.value}>{props.children}</MyContext>;\n      }", vec![ExpectedError::id("providerValue")]),
        module_invalid("\n      const owner = getOwner();\n      const [signal] = createSignal();\n      createEffect(() => runWithOwner(owner, () => console.log(signal())));", vec![err_line("badUnnamedDerivedSignal", 4)]),
        module_invalid("\n      function Component() {\n        const owner = getOwner();\n        const [signal] = createSignal();\n        createEffect(() => runWithOwner(owner, () => console.log(signal())));\n      }", vec![err_line("badUnnamedDerivedSignal", 5)]),
        module_invalid("\n      function Component(props) {\n        const style = props.big ? () => ({ fontSize: props.size }) : undefined;\n        return <div style={style && style()} />;\n      }", vec![err_line("untrackedReactive", 3), err_line("badUnnamedDerivedSignal", 3)]),
        module_invalid("\n      import { createSignal } from \"solid-js\";\n      import { dynamic } from \"some-lib\";\n      function Component() {\n        const [count, setCount] = createSignal(0);\n        const Test = dynamic(() => test(count()));\n        return <Test />;\n      }", vec![err_line("badUnnamedDerivedSignal", 6)]),
        module_invalid("\n      import { createSignal } from \"solid-js\";\n      import { dynamicComponent } from \"some-lib\";\n      function Component() {\n        const [count, setCount] = createSignal(0);\n        const Test = dynamicComponent(() => test(count()));\n        return <Test />;\n      }", vec![err_line("badUnnamedDerivedSignal", 6)]),
        module_invalid("\n      const [count, setCount] = createSignal(0);\n      createEffect(async () => {\n        await Promise.resolve();\n        console.log(count());\n      });", vec![err_line("noAsyncTrackedScope", 3)]),
        module_invalid("\n      const [photos, setPhotos] = createSignal([]);\n      createEffect(async () => {\n        const res = await fetch(\"https://jsonplaceholder.typicode.com/photos?_limit=20\");\n        setPhotos(await res.json());\n      });", vec![err_line("noAsyncTrackedScope", 3)]),
        module_invalid("\n      const [signal] = createSignal(\"red\");\n      css`color: ${signal}`;", vec![err_line("badSignal", 3)]),
        module_invalid("\n      const [signal] = createSignal(\"red\");\n      const f = () => signal();\n      css`color: ${f}`;", vec![err_line("badSignal", 4)]),
        module_invalid("\n      function createCustomStore() {\n        const [store, updateStore] = createStore({});\n        return mapArray(\n          [],\n          (item) => store.path.to.field\n        );\n      }", vec![ExpectedError::id("untrackedReactive")]),
        module_invalid("\n      const [array] = createSignal([]);\n      const result = mapArray(array, (item, i) => {\n        i()\n      });", vec![err_line("untrackedReactive", 4)]),
        module_invalid("\n      const [array] = createSignal([]);\n      const result = indexArray(array, (item) => {\n        item()\n      });", vec![err_line("untrackedReactive", 4)]),
        module_invalid("\n      const [signal] = createSignal();\n      let el = <Component staticProp={signal()} />;", vec![ExpectedError::id("untrackedReactive")]),
        module_invalid("\n      const [signal] = createSignal(0);\n      useExample(signal())", vec![ExpectedError::id("untrackedReactive")]),
        module_invalid("\n      const [signal] = createSignal(0);\n      useExample([signal()])", vec![ExpectedError::id("untrackedReactive")]),
        module_invalid("\n      const [signal] = createSignal(0);\n      useExample({ value: signal() })", vec![ExpectedError::id("untrackedReactive")]),
        module_invalid("\n      const [signal] = createSignal(0);\n      useExample((() => signal())())", vec![ExpectedError::id("expectedFunctionGotExpression")]),
        module_invalid("\n      const Component = _props => {\n        const props = merge({ value: \"default\" }, _props);\n        const value = props.value;\n        return <div>{value}</div>;\n      };", vec![err_line("untrackedReactive", 4)]),
        module_invalid("\n      const Component = props => {\n        const rest = omit(props, \"value\");\n        console.log(rest.other);\n        return null;\n      };", vec![err_line("untrackedReactive", 4)]),
        module_invalid("\n      const Component = () => {\n        const projected = createProjection(draft => {});\n        console.log(projected.value);\n        return null;\n      };", vec![err_line("untrackedReactive", 4)]),
        module_invalid("\n      const Component = () => {\n        const [value, setValue] = createOptimistic(0);\n        console.log(value());\n        return null;\n      };", vec![err_line("untrackedReactive", 4)]),
        module_invalid("\n      const Component = () => {\n        const [state, setState] = createOptimisticStore({});\n        console.log(state.value);\n        return null;\n      };", vec![err_line("untrackedReactive", 4)]),
        module_invalid("\n      const [id, setId] = createSignal(1);\n      const user = createMemo(async () => {\n        const response = await fetch(\"/api/users\");\n        return response.json() + id();\n      });", vec![err_line("readAfterAwait", 5)]),
        module_invalid("\n      function Component(props) {\n        const data = createMemo(async () => {\n          const response = await fetch(\"/api\");\n          return response.json() + props.suffix;\n        });\n        return <div>{data()}</div>;\n      }", vec![err_line("readAfterAwait", 5)]),
        module_invalid("\n      import { createSignal } from \"solid-js\";\n      import { dynamic } from \"@solidjs/web\";\n      const [count, setCount] = createSignal(1);\n      const Test = dynamic(async () => {\n        await tick();\n        return test(count());\n      });", vec![err_line("readAfterAwait", 7)]),
        module_invalid("\n      import { createSignal } from \"solid-js\";\n      import { dynamicComponent } from \"@solidjs/web\";\n      const [count, setCount] = createSignal(1);\n      const Test = dynamicComponent(async () => {\n        await tick();\n        return test(count());\n      });", vec![err_line("readAfterAwait", 7)]),
        module_invalid("\n      import { dynamicComponent as choose } from \"@solidjs/web\";\n      function Component(props) {\n        const Test = choose(async () => {\n          await tick();\n          return props.view;\n        });\n        return <Test />;\n      }", vec![err_line("readAfterAwait", 6)]),
        module_invalid("\n      const [count, setCount] = createSignal(1);\n      const [derived, setDerived] = createSignal(async () => {\n        await tick();\n        return count() * 2;\n      });", vec![err_line("readAfterAwait", 5)]),
        module_invalid("\n      const [urls, setUrls] = createSignal([]);\n      const [weight, setWeight] = createSignal(1);\n      const total = createMemo(async () => {\n        let sum = 0;\n        for (const url of urls()) {\n          sum += (await fetch(url)).size * weight();\n        }\n        return sum;\n      });", vec![err_line("readAfterAwait", 7)]),
        module_invalid("\n      const [items, setItems] = createSignal([]);\n      function useCartTotal() {\n        const list = items();\n        return () => list.reduce((sum, item) => sum + item.price, 0);\n      }", vec![err_line("staleCapture", 4)]),
        module_invalid("\n      const [items, setItems] = createSignal([]);\n      function useCount() {\n        const total = items().length;\n        return () => total;\n      }", vec![err_line("staleCapture", 4)]),
        module_invalid("\n      const [theme, setTheme] = createSignal(\"dark\");\n      function Component() {\n        const current = theme();\n        return <button onClick={() => console.log(current)}>theme</button>;\n      }", vec![err_line("staleCapture", 4)]),
        module_invalid("\n      const [count, setCount] = createSignal(0);\n      const useStale = () => {\n        const value = count();\n        return () => value + 1;\n      };", vec![err_line("staleCapture", 4)]),
        module_invalid("\n      const [n] = createSignal(1);\n      const Component = () => {\n        const current = n();\n        const onClick = () => console.log(current);\n        return <button onClick={onClick}>x</button>;\n      };", vec![err_line("staleCapture", 4)]),
        module_invalid("\n      const [n] = createSignal(1);\n      const Component = () => {\n        const current = n();\n        function onClick() {\n          console.log(current);\n        }\n        return <button onClick={onClick}>x</button>;\n      };", vec![err_line("staleCapture", 4)]),
        module_invalid("\n      const [n] = createSignal(1);\n      function Component() {\n        const current = n();\n        const onClick = () => console.log(current);\n        return <button onClick={onClick}>x</button>;\n      }", vec![err_line("staleCapture", 4)]),
        module_invalid("\n      const [n] = createSignal(1);\n      const total = createMemo(() => {\n        const value = n();\n        const read = () => value;\n        return read;\n      });", vec![err_line("staleCapture", 4)]),
        module_invalid("\n      const [count, setCount] = createSignal(0);\n      function useStale() {\n        const value = count();\n        return () => value + 1;\n      }", vec![err_line("staleCapture", 4)]),
        module_invalid("\n      const [id, setId] = createSignal(1);\n      const [data] = createResource(async () => id(), async (v) => fetch(\"/api/\" + v));", vec![err_line("noAsyncTrackedScope", 3)]),
        module_invalid("\n      function Component(props) {\n        const { item } = props;\n        return <div>{item}</div>;\n      }", vec![err_line("untrackedReactive", 3)]),
    ];

    run_rule_tester(&fixture_dir, "solid-reactivity", &valid, &invalid);
}

#[test]
fn solid_reactivity_regressions_match_go_tests() {
    let _guard = BareNamesGuard::enter(false);
    let fixture_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/minimal");

    let valid = vec![
        ValidCase::new("import { createSignal } from \"./other\";\nexport function A() {\n  const [count] = createSignal(0);\n  const v = count();\n  return <div>{v}</div>;\n}\nimport { createSignal } from \"solid-js\";", "react.tsx"),
        ValidCase::new("import { createSignal } from \"solid-js\";\nexport function A() {\n  const [count] = createSignal(0);\n  return <input value={count} />;\n}", "react.tsx").with_options("{\"solidVersion\":2}"),
        ValidCase::new("import { createSignal } from \"solid-js\";\nexport function A() {\n  const [count] = createSignal(0);\n  return <input value={count} />;\n}", "react.tsx").with_options("{\"solidVersion\":\"2\"}"),
        ValidCase::new("import { createSignal } from \"solid-js\";\nexport function A() {\n  const [count] = createSignal(0);\n  return <input value={count} />;\n}", "react.tsx").with_options("{\"solidVersion\":\"2.0\"}"),
    ];

    let invalid = vec![
        InvalidCase::new(
            "import { createSignal } from \"solid-js\";\nexport function Late() {\n  let late: () => number;\n  [late] = createSignal(2);\n  const l = late();\n  return <div>{l}</div>;\n}",
            "react.tsx",
            vec![err_line("noWrite", 4), err_line("untrackedReactive", 5)],
        ),
        InvalidCase::new(
            "import { createSignal } from \"solid-js\";\nexport function Late() {\n  let late: () => number;\n  [late] = createSignal(2);\n  return <div>{late()}</div>;\n}",
            "react.tsx",
            vec![err_line("noWrite", 4)],
        ),
        InvalidCase::new(
            "import { createStore, createSignal, useTransition, createOptimistic, createOptimisticStore } from \"solid-js\";\nexport function Late() {\n  let late: () => number;\n  let st: any;\n  let tr: any;\n  let op: any;\n  let ops: any;\n  [late] = createSignal(2);\n  [st] = createStore({ a: 1 });\n  [tr] = useTransition();\n  [op] = createOptimistic(0);\n  [ops] = createOptimisticStore({});\n  const l = late();\n  const m = op();\n  return <div>{l}{m}{st.a}{tr}{ops.a}</div>;\n}",
            "react.tsx",
            vec![
                err_line("noWrite", 8),
                err_line("noWrite", 9),
                err_line("noWrite", 10),
                err_line("noWrite", 11),
                err_line("noWrite", 12),
                err_line("untrackedReactive", 13),
                err_line("untrackedReactive", 14),
                err_line("badSignal", 15),
            ],
        ),
        InvalidCase::new(
            "import { createSignal } from \"solid-js\";\nexport function A() {\n  const [count] = createSignal(0);\n  const v = count();\n  return <div>{v}</div>;\n}\nimport { createSignal as cs2 } from \"solid-js\";\nexport const B = cs2;",
            "react.tsx",
            vec![err_line("untrackedReactive", 4)],
        ),
        InvalidCase::new(
            "import { createSignal as a } from \"solid-js\";\nimport { createSignal } from \"solid-js\";\nexport function A() {\n  const [count] = createSignal(0);\n  const v = count();\n  return <div>{v}</div>;\n}",
            "react.tsx",
            vec![err_line("untrackedReactive", 5)],
        ),
        InvalidCase::new(
            "import { createSignal as a } from \"solid-js\";\nexport function A() {\n  const [count] = a(0);\n  const v = count();\n  return <div>{v}</div>;\n}\nimport { createSignal } from \"solid-js\";",
            "react.tsx",
            vec![err_line("untrackedReactive", 4)],
        ),
        InvalidCase::new(
            "import { createSignal } from \"solid-js\";\nexport function A() {\n  const [count] = createSignal(0);\n  return <input value={count} />;\n}",
            "react.tsx",
            vec![err_line("badSignal", 4)],
        ),
    ];

    run_rule_tester(&fixture_dir, "solid-reactivity", &valid, &invalid);
}
