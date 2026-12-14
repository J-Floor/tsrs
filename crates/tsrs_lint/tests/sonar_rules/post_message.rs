use std::path::PathBuf;

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, run_rule_tester};

struct TempFixtureDir(PathBuf);

impl TempFixtureDir {
    fn new(name: &str, tsconfig: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("tsrs_lint_sonar_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("create temp fixture dir");
        std::fs::write(dir.join("tsconfig.json"), tsconfig).expect("write tsconfig.json");
        Self(dir)
    }
}

impl Drop for TempFixtureDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

const DOM_MODULE_TSCONFIG: &str = r#"{
  "compilerOptions": {
    "jsx": "preserve",
    "target": "esnext",
    "module": "commonjs",
    "moduleDetection": "force",
    "strict": true,
    "esModuleInterop": true,
    "lib": ["es2015", "es2017", "esnext", "DOM"],
    "experimentalDecorators": true,
    "skipLibCheck": true,
    "skipDefaultLibCheck": true,
    "types": []
  },
  "include": ["**/*.ts", "**/*.tsx"]
}"#;

const DOM_SCRIPT_TSCONFIG: &str = r#"{
  "compilerOptions": {
    "jsx": "preserve",
    "target": "esnext",
    "module": "commonjs",
    "strict": true,
    "esModuleInterop": true,
    "lib": ["es2015", "es2017", "esnext", "DOM"],
    "experimentalDecorators": true,
    "skipLibCheck": true,
    "skipDefaultLibCheck": true,
    "types": []
  },
  "include": ["**/*.ts", "**/*.tsx"]
}"#;

#[test]
fn test_post_message() {
    let dir = TempFixtureDir::new("post_message", DOM_MODULE_TSCONFIG);
    run_rule_tester(
        &dir.0,
        "post-message",
        &[
            ValidCase::ts(
                r#"
      var someWindow1 = window.open("url", "name");
      someWindow1.postMessage("message", "receiver");
            "#,
            ),
            ValidCase::ts(
                r#"
      postMessage("message", "receiver");
            "#,
            ),
            ValidCase::ts(
                r#"
      postMessage("message");
      postMessage("message", "*", "something", "something else");
            "#,
            ),
            ValidCase::ts(
                r#"
      window.addEventListener("message", function(event) {
        if (event.origin !== "http://example.org")
          return;
        console.log(event.data);
      });
            "#,
            ),
            ValidCase::ts(
                r#"
      window.onmessage = function(event) {
        if (event.origin !== "http://example.org")
          return;
        console.log(event.data);
      };
            "#,
            ),
            ValidCase::ts(
                r#"
      function handleMessage(event) {
        if (event.origin !== "http://example.org")
          return;
      }
      globalThis.onmessage = handleMessage;
            "#,
            ),
            ValidCase::ts(
                r#"
      const target = window;
      const handleMessage = event => {
        if (event.origin !== "http://example.org")
          return;
      };
      target.onmessage = handleMessage;
            "#,
            ),
            ValidCase::ts(
                r"
      const socket = new WebSocket('wss://example.org');
      socket.onmessage = function(event) {
        console.log(event.data);
      };
            ",
            ),
            ValidCase::ts(
                r"
      const eventWindowChannel = new WebSocket('wss://example.org');
      eventWindowChannel.onmessage = function(event) {
        console.log(event.data);
      };
            ",
            ),
            ValidCase::ts(
                r"
      window.onmessage ??= function(event) {
        console.log(event.data);
      };
      window.onmessage ||= function(event) {
        console.log(event.data);
      };
            ",
            ),
            ValidCase::ts(
                r"
      window['onmessage'] = function(event) {
        console.log(event.data);
      };
      const property = 'onmessage';
      window[property] = function(event) {
        console.log(event.data);
      };
            ",
            ),
            ValidCase::ts(
                r#"
      window.onmessage = null;
      window.onmessage = "not a function";
      window.onmessage = function() {};
      window.onmessage = function(...not_an_identifier) {};
            "#,
            ),
            ValidCase::ts(
                r#"
      window.onmessage = function(event) {
        const e = event || event.originalEvent;
        if (e.origin !== "http://example.org")
          return;
        console.log(e.data);
      };
            "#,
            ),
            ValidCase::ts(
                r#"
      const handleMessage = event => {
        if (event.origin !== "http://example.org")
          return;
      };
      window.addEventListener("message", handleMessage);
            "#,
            ),
            ValidCase::ts(
                r"
      self.onmessage = function(event) {
        console.log(event.data);
      };
            ",
            ),
            ValidCase::ts(
                r"
      const target = self;
      target.onmessage = function(event) {
        console.log(event.data);
      };
            ",
            ),
            ValidCase::ts(
                r"
      if (typeof window === 'undefined') {
        window = self;
      }
      window.onmessage = function(event) {
        console.log(event.data);
      };
            ",
            ),
            ValidCase::ts(
                r"
      function bootstrapWorker() {
        if (typeof window === 'undefined') {
          window = self;
        }
      }
      window.onmessage = function(event) {
        console.log(event.data);
      };
            ",
            ),
            ValidCase::ts(
                r#"
      define(function (require, exports, module) {
        if (typeof window == "undefined") {
          if (typeof self != "undefined") window = self;
          if (typeof global != "undefined") window = global;
        }
        window.onmessage = function (event) {
          console.log(event.data);
        };
      });
            "#,
            ),
            ValidCase::ts(
                r"
      type WorkerScope = { onmessage: (event: MessageEvent) => void };
      function register(globalThis: WorkerScope) {
        globalThis.onmessage = function(event) {
          console.log(event.data);
        };
      }
            ",
            ),
            ValidCase::ts(
                r#"
      if (typeof window === 'undefined') {
        window = self;
      }
      window.addEventListener("message", function(event) {
        console.log(event.data);
      });
            "#,
            ),
            ValidCase::ts(
                r#"
      if (typeof window === 'undefined') {
        window = global;
      }
      window.addEventListener("message", function(event) {
        console.log(event.data);
      });
            "#,
            ),
            ValidCase::ts(
                r#"
      define(function (require, exports, module) {
        if (typeof window == "undefined") {
          if (typeof self != "undefined") window = self;
          if (typeof global != "undefined") window = global;
        }
        window.addEventListener("message", function (event) {
          console.log(event.data);
        });
      });
            "#,
            ),
            ValidCase::ts(
                r#"
      window.addEventListener("missing listener");
      window.addEventListener("message", "not a function");
      not_a_win_dow.addEventListener("message", () => {});
      window.addEventListener("message", () => {});
      window.addEventListener("message", (...not_an_identifier) => {});
            "#,
            ),
            ValidCase::ts(
                r#"
      window.addEventListener("click", function(event) {
        if (event.data !== "http://example.org")
          return;
        console.log(event.data);
      });
            "#,
            ),
            ValidCase::ts(
                r#"
      const processEvent = event => {
        if (event.origin !== "http://example.org") return
      }
      window.addEventListener('message', processEvent);
      "#,
            ),
            ValidCase::ts(
                r#"
      const processEvent = event => {
        if (event.origin !== "http://example.org") return
      }
      window.addEventListener('message', event => processEvent(event));
      "#,
            ),
            ValidCase::ts(
                r#"
      window.addEventListener("message", function(event) {
        if (event.originalEvent.origin !== "http://example.org")
          return;
      });
      "#,
            ),
            ValidCase::ts(
                r#"
      window.addEventListener("message", function(event) {
        if (event.originalEvent.origin === "http://example.org" || event.origin === "http://example.org")
          return;
      });
      "#,
            ),
            ValidCase::ts(
                r#"
      window.addEventListener("message", function(event) {
        const _event = event.originalEvent || event;
        if (_event.origin !== "http://example.org")
          return;
      });
      window.addEventListener("message", function(event) {
        const _event = event || event.originalEvent;
        if (_event.origin !== "http://example.org")
          return;
      });
      "#,
            ),
            ValidCase::ts(
                r#"
      window.addEventListener("message", function(event) {
        var origin =  event.originalEvent.origin || event.origin
        if (origin !== "http://example.org")
          return;
      });
      window.addEventListener("message", function(event) {
        var origin =  event.origin || event.originalEvent.origin
        if (origin !== "http://example.org")
          return;
      });
      "#,
            ),
            ValidCase::ts(
                r#"
      const workerWindow = new WebSocket('wss://example.org');
      workerWindow.addEventListener("message", function(event) {
        console.log(event.data);
      });
            "#,
            ),
            ValidCase::ts(
                r#"
      const workerWindow = new WebSocket('wss://example.org');
      workerWindow.postMessage("message", "*");
            "#,
            ),
            ValidCase::ts(
                r#"
      const worker = new Worker('worker.js');
      worker.addEventListener("message", function(event) {
        console.log(event.data);
      });
            "#,
            ),
            ValidCase::ts(
                r#"
      const { port1 } = new MessageChannel();
      port1.addEventListener("message", function(event) {
        console.log(event.data);
      });
            "#,
            ),
            ValidCase::ts(
                r#"
      const channel = new BroadcastChannel('name');
      channel.addEventListener("message", function(event) {
        console.log(event.data);
      });
            "#,
            ),
            ValidCase::ts(
                r#"
      function send<T extends { postMessage(message: string, origin: string): void }>(target: T) {
        target.postMessage("message", "*");
      }
      send(window);
            "#,
            ),
        ],
        &[
            InvalidCase::ts(
                r#"
      var someWindow1 = window.open("url", "name");
      someWindow1.postMessage("message", "*");
            "#,
                vec![
                    ExpectedError::id("specifyTarget")
                        .with_description("Specify a target origin for this message."),
                ],
            ),
            InvalidCase::ts(
                r#"
      interface Frame extends Window {}
      declare const frame: Frame;
      frame.postMessage("message", "*");
            "#,
                vec![ExpectedError::id("specifyTarget")],
            ),
            InvalidCase::ts(
                r#"
      type W = Window & typeof globalThis;
      declare const target: W;
      target.postMessage("message", "*");
            "#,
                vec![ExpectedError::id("specifyTarget")],
            ),
            InvalidCase::ts(
                r#"
      function sendTo<T extends Window>(target: T) {
        target.postMessage("message", "*");
      }
            "#,
                vec![ExpectedError::id("specifyTarget")],
            ),
            InvalidCase::ts(
                r#"
      interface Frame extends Window {}
      declare const target: Frame | Worker;
      target.postMessage("message", "*");
            "#,
                vec![ExpectedError::id("specifyTarget")],
            ),
            InvalidCase::ts(
                r#"
      interface Tagged { tag: string }
      interface Frame extends Window {}
      declare const target: Frame & Tagged;
      target.postMessage("message", "*");
            "#,
                vec![ExpectedError::id("specifyTarget")],
            ),
            InvalidCase::ts(
                r#"
      interface Frame extends Window {}
      declare const frame: Frame;
      frame.addEventListener("message", function(event) {
        console.log(event.data);
      });
            "#,
                vec![
                    ExpectedError::id("verifyOrigin")
                        .with_description("Verify the origin of the received message."),
                ],
            ),
            InvalidCase::ts(
                r#"
      interface FakeWindow { postMessage(message: string, origin: string): void; frames: number }
      declare const fake: FakeWindow;
      fake.postMessage("message", "*");
            "#,
                vec![ExpectedError::id("specifyTarget")],
            ),
            InvalidCase::ts(
                r#"
      postMessage("message", "*");
            "#,
                vec![ExpectedError::id("specifyTarget")],
            ),
            InvalidCase::ts(
                r#"
      var someWindow2 = document.getElementById("frameId").contentWindow;
      someWindow2.postMessage("message", "*");
            "#,
                vec![ExpectedError::id("specifyTarget")],
            ),
            InvalidCase::ts(
                r#"
      var someWindow3 = window.frames[1];
      someWindow3.postMessage("message", "*");
            "#,
                vec![ExpectedError::id("specifyTarget")],
            ),
            InvalidCase::ts(
                r#"
      getWindow().postMessage("message", "*");
            "#,
                vec![ExpectedError::id("specifyTarget")],
            ),
            InvalidCase::ts(
                r#"
      window.addEventListener("message", function(event) {
        console.log(event.data);
      });
            "#,
                vec![ExpectedError::id("verifyOrigin")],
            ),
            InvalidCase::ts(
                r"
      window.onmessage = function(event) {
        console.log(event.data);
      };
            ",
                vec![ExpectedError::id("verifyOrigin")],
            ),
            InvalidCase::ts(
                r"
      function handleMessage(event) {
        console.log(event.data);
      }
      globalThis.onmessage = handleMessage;
            ",
                vec![ExpectedError::id("verifyOrigin")],
            ),
            InvalidCase::ts(
                r"
      const window = self;
      globalThis.onmessage = event => {
        console.log(event.data);
      };
            ",
                vec![ExpectedError::id("verifyOrigin")],
            ),
            InvalidCase::ts(
                r"
      const target = window;
      const handleMessage = function (event) {
        console.log(event.data);
      };
      target.onmessage = handleMessage;
            ",
                vec![ExpectedError::id("verifyOrigin")],
            ),
            InvalidCase::ts(
                r#"
      const handleMessage = event => {
        console.log(event.data);
      };
      window.addEventListener("message", handleMessage);
            "#,
                vec![ExpectedError::id("verifyOrigin")],
            ),
            InvalidCase::ts(
                r#"
      const window = self;
      window.addEventListener("message", function(event) {
        console.log(event.data);
      });
            "#,
                vec![ExpectedError::id("verifyOrigin")],
            ),
            InvalidCase::ts(
                r#"
      function eventHandler(event) {
        console.log(event.data);
      }
      window.addEventListener("message", eventHandler);
            "#,
                vec![ExpectedError::id("verifyOrigin")],
            ),
            InvalidCase::ts(
                r#"
      window.addEventListener("message", function(event) {
        if (event.data !== "http://example.org")
          return;
        console.log(event.data);
      });
            "#,
                vec![ExpectedError::id("verifyOrigin")],
            ),
            InvalidCase::ts(
                r#"
      const eventType = "message";
      window.addEventListener(eventType, function(event) {
        if (event.data !== "http://example.org")
          return;
        console.log(event.data);
      });
            "#,
                vec![ExpectedError::id("verifyOrigin")],
            ),
            InvalidCase::ts(
                r#"
      window.addEventListener("message", function(event) {
        var origin =  event.originalEvent.origin || event.origin;
      });
      "#,
                vec![ExpectedError::id("verifyOrigin")],
            ),
            InvalidCase::ts(
                r#"
      window.addEventListener("message", function(event) {
        event.originalEvent.origin || event.origin;
      });
      "#,
                vec![ExpectedError::id("verifyOrigin")],
            ),
        ],
    );

    // Top-level `this` is `typeof globalThis` only in script mode (not forced-module mode).
    let script_dir = TempFixtureDir::new("post_message_script", DOM_SCRIPT_TSCONFIG);
    run_rule_tester(
        &script_dir.0,
        "post-message",
        &[],
        &[InvalidCase::ts(
            r#"
      this.postMessage("message", "*");
            "#,
            vec![ExpectedError::id("specifyTarget")],
        )],
    );
}
