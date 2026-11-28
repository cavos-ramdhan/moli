use super::*;

#[test]
fn custom_element_reactions_preserve_dom_exceptions_through_nested_callbacks() {
    let mut vm = new_storage_page_task_executor_test_vm("https://reaction-exception.test/");
    let source = format!(
        "(() => {{const checks = {}; return JSON.stringify([checks.length, checks.filter(row => !row.passed)]);}})()",
        include_str!("reaction_exceptions.js")
    );
    assert_eq!(vm.eval(&source).unwrap(), "[296,[]]");
}

#[tokio::test(flavor = "current_thread")]
async fn child_document_write_custom_element_reaction_queue_wpt_shape() {
    let loader = ResourceRequestClient::new(&moli_fetch::FetchConfig::default()).expect("loader");
    let mut vm = new_page_task_executor_test_vm_with_loader(
        "https://custom-element-reaction-queue.test/",
        &loader,
    );

    vm.eval(
        r#"
            (() => {
              globalThis.__reactionQueueResult = "pending";
              new Promise((resolve) => {
                const frame = document.createElement("iframe");
                frame.srcdoc = "";
                frame.onload = () => resolve(frame.contentWindow);
                (document.body || document.documentElement || document).appendChild(frame);
              }).then((contentWindow) => {
                try {
                  const contentDocument = contentWindow.document;
                  contentDocument.write('<test-element id="first-element">');
                  contentDocument.write('<test-element id="second-element">');

                  const element1 = contentDocument.getElementById("first-element");
                  const element2 = contentDocument.getElementById("second-element");
                  const log = [];

                  class TestElement extends contentWindow.HTMLElement {
                    constructor() {
                      super();
                      log.push(`constructed:${this.id}`);
                    }
                    connectedCallback() {
                      log.push(`connected:${this.id}`);
                    }
                    attributeChangedCallback(name, oldValue, newValue, namespace) {
                      log.push([
                        "attribute",
                        this.id,
                        name,
                        oldValue,
                        newValue,
                        this.getAttributeNS(namespace, name)
                      ].join(":"));
                    }
                    static get observedAttributes() { return ["id"]; }
                  }

                  contentWindow.customElements.define("test-element", TestElement);
                  globalThis.__reactionQueueResult = JSON.stringify({
                    element1: element1 && element1.localName,
                    element2: element2 && element2.localName,
                    element1ProtoAfterUpgrade:
                      element1 && Object.getPrototypeOf(element1) === TestElement.prototype,
                    element2ProtoAfterUpgrade:
                      element2 && Object.getPrototypeOf(element2) === TestElement.prototype,
                    log
                  });
                } catch (error) {
                  globalThis.__reactionQueueResult =
                    "throw:" + error.name + ":" + error.message;
                }
              }, (error) => {
                globalThis.__reactionQueueResult =
                  "reject:" + error.name + ":" + error.message;
              });
              return "scheduled";
            })()
            "#,
    )
    .expect("child document.write custom element WPT shape should evaluate");

    let expected = r#"{"element1":"test-element","element2":"test-element","element1ProtoAfterUpgrade":true,"element2ProtoAfterUpgrade":true,"log":["constructed:first-element","attribute:first-element:id::first-element:first-element","connected:first-element","constructed:second-element","attribute:second-element:id::second-element:second-element","connected:second-element"]}"#;
    advance_page_task_executor_until_eval_equals(
        &mut vm,
        &loader,
        "globalThis.__reactionQueueResult",
        expected,
        "child document.write custom-element reaction queue",
    )
    .await;

    let result = vm
        .eval("globalThis.__reactionQueueResult")
        .expect("child document.write custom element WPT shape result should evaluate");

    assert_eq!(result, expected);
}

#[test]
fn child_document_write_constructs_predefined_custom_elements_without_a_body() {
    // Give the two iframe siblings an element parent instead of an empty Document.
    let mut vm = new_storage_html_test_vm("https://document-write-custom-elements.test/");

    vm.eval(
        r#"
            (() => {
              const target = document.body || document.documentElement || document;
              window.__writeCustomElementFrames = ["write", "writeln"].map(() => {
                const frame = document.createElement("iframe");
                target.appendChild(frame);
                frame.srcdoc = "";
                return frame;
              });
              return "scheduled";
            })()
            "#,
    )
    .expect("child document.write predefined custom element setup should evaluate");
    vm.drain_pending_child_frame_work_for_test();

    let result = vm
        .eval(
            r#"
            (() => {
              const exercise = (frame, method, name) => {
                const childWindow = frame.contentWindow;
                const childDocument = frame.contentDocument;
                // Empty srcdoc still creates a body; exercise the bodyless parser path.
                childDocument.body?.remove();
                if (childDocument.body !== null) {
                  throw new Error("document.write fixture must start without a body");
                }
                const registry = childWindow.customElements;
                const headName = `${name}-head`;
                const headConstruction = [];
                let constructorCount = 0;
                let errorName = null;
                childWindow.addEventListener("error", event => {
                  errorName = event.error && event.error.name;
                  event.preventDefault();
                }, { once: true });
                class DefinedElement extends childWindow.HTMLElement {
                  constructor() {
                    super();
                    constructorCount++;
                  }
                }
                // A customized head is constructed before the parser creates a body.
                class DefinedHead extends childWindow.HTMLHeadElement {
                  constructor() {
                    super();
                    headConstruction.push({
                      bodyMissing: childDocument.body === null,
                      connected: this.isConnected,
                      ownerDocument: this.ownerDocument === childDocument
                    });
                  }
                }
                registry.define(name, DefinedElement);
                registry.define(headName, DefinedHead, { extends: "head" });
                const definitionBeforeWrite = registry.get(name) === DefinedElement &&
                  registry.get(headName) === DefinedHead;

                childDocument[method](`<head is="${headName}"></head><${name}></${name}>`);
                const element = childDocument.querySelector(name);
                return {
                  registryPreserved: childWindow.customElements === registry,
                  definitionBeforeWrite,
                  definitionAfterWrite: registry.get(name) === DefinedElement &&
                    registry.get(headName) === DefinedHead,
                  headConstruction,
                  customHead: childDocument.head instanceof DefinedHead,
                  constructorCount,
                  errorName,
                  htmlElement: element instanceof childWindow.HTMLElement,
                  customElement: element instanceof DefinedElement,
                  ownerDocument: element.ownerDocument === childDocument
                };
              };

              const [writeFrame, writelnFrame] = window.__writeCustomElementFrames;
              return JSON.stringify({
                write: exercise(writeFrame, "write", "write-defined-element"),
                writeln: exercise(writelnFrame, "writeln", "writeln-defined-element")
              });
            })()
            "#,
        )
        .expect("child document.write predefined custom element result should evaluate");

    let result: serde_json::Value =
        serde_json::from_str(&result).expect("document.write construction result should be JSON");
    let expected = serde_json::json!({
        "registryPreserved": true,
        "definitionBeforeWrite": true,
        "definitionAfterWrite": true,
        "headConstruction": [{
            "bodyMissing": true,
            "connected": false,
            "ownerDocument": true
        }],
        "customHead": true,
        "constructorCount": 1,
        "errorName": null,
        "htmlElement": true,
        "customElement": true,
        "ownerDocument": true
    });
    for method in ["write", "writeln"] {
        assert_eq!(result[method], expected, "document.{method}");
    }
}
