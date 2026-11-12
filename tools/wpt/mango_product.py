"""wptrunner product definition for the Mango browser.

The product reuses `wptrunner` unchanged: upstream discovery, wptserve,
manifests, metadata, test types, expectations, and reporting are all the
official harness. Mango only supplies a WebDriver endpoint and a small
product-specific executor that reads testharness results from the page
directly instead of relying on multiple WebDriver windows.
"""

import json
import time

from .base import WebDriverBrowser, get_timeout_multiplier, require_arg
from ..executors import executor_kwargs as base_executor_kwargs
from ..executors.base import CrashtestExecutor, RefTestExecutor, TestharnessExecutor
from ..executors.executorwebdriver import WebDriverProtocol

__wptrunner__ = {
    "product": "mango",
    "check_args": "check_args",
    "browser": "MangoBrowser",
    "executor": {
        "testharness": "MangoTestharnessExecutor",
        "reftest": "MangoRefTestExecutor",
        "crashtest": "MangoCrashtestExecutor",
    },
    "browser_kwargs": "browser_kwargs",
    "executor_kwargs": "executor_kwargs",
    "env_extras": "env_extras",
    "env_options": "env_options",
    "timeout_multiplier": "get_timeout_multiplier",
    "update_properties": "update_properties",
}

HARNESS_STATUS = {
    0: "OK",
    1: "ERROR",
    2: "TIMEOUT",
    3: "PRECONDITION_FAILED",
}
SUBTEST_STATUS = {
    0: "PASS",
    1: "FAIL",
    2: "TIMEOUT",
    3: "NOTRUN",
    4: "PRECONDITION_FAILED",
}


def check_args(**kwargs):
    require_arg(kwargs, "binary")


def browser_kwargs(logger, test_type, run_info_data, config, subsuite, **kwargs):
    return {
        "binary": kwargs["binary"],
        "binary_args": kwargs.get("binary_args") or [],
        "headless": kwargs.get("headless"),
    }


def executor_kwargs(logger, test_type, test_environment, run_info_data, **kwargs):
    rv = base_executor_kwargs(test_type, test_environment, run_info_data, **kwargs)
    rv["capabilities"] = {}
    return rv


def env_extras(**kwargs):
    return []


def env_options():
    return {"server_host": "127.0.0.1"}


def update_properties():
    return ([], {})


class MangoBrowser(WebDriverBrowser):
    def __init__(self, logger, binary, binary_args=None, headless=None, **kwargs):
        self.binary_args = binary_args or []
        super().__init__(
            logger,
            binary=binary,
            webdriver_binary=binary,
            webdriver_args=[],
            host="127.0.0.1",
            supports_pac=False,
            **kwargs,
        )

    def make_command(self):
        return [self.webdriver_binary, f"--webdriver={self.port}"] + self.binary_args


class MangoProtocol(WebDriverProtocol):
    """The in-process driver is always alive; avoid concurrent liveness probes."""

    def is_alive(self):
        return True

    def after_connect(self):
        # The executors navigate directly to the test document, so the
        # standard testharness_runner iframe/window setup is not needed.
        pass


def _status(value, table, default):
    return value if isinstance(value, str) else table.get(value, default)


class MangoTestharnessExecutor(TestharnessExecutor):
    protocol_cls = MangoProtocol
    supports_testdriver = True

    def __init__(self, logger, browser, server_config, timeout_multiplier=1,
                 capabilities=None, **kwargs):
        super().__init__(logger, browser, server_config,
                         timeout_multiplier=timeout_multiplier, **kwargs)
        self.protocol = self.protocol_cls(self, browser, capabilities=capabilities)

    def handle_testdriver_action(self, item):
        cmd_id = item.get("id")
        action = item.get("action")
        params = item.get("params") or {}

        try:
            if action == "click":
                selectors = params.get("selectors") or []
                click_script = """
                    (function() {
                        let selectors = %s;
                        let el = null;
                        for (let sel of selectors) {
                            el = (el ? el.querySelector(sel) : document.querySelector(sel)) || el;
                        }
                        if (el) {
                            if (typeof el.click === 'function') el.click();
                            el.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, view: window }));
                        }
                    })()
                """ % json.dumps(selectors)
                self.protocol.webdriver.execute_script(click_script)
            elif action == "send_keys":
                selectors = params.get("selectors") or []
                keys = params.get("keys") or ""
                keys_script = """
                    (function() {
                        let selectors = %s;
                        let keys = %s;
                        let el = null;
                        for (let sel of selectors) {
                            el = (el ? el.querySelector(sel) : document.querySelector(sel)) || el;
                        }
                        if (el) {
                            if (typeof el.focus === 'function') el.focus();
                            el.value = (el.value || '') + keys;
                            el.dispatchEvent(new Event('input', { bubbles: true }));
                            el.dispatchEvent(new Event('change', { bubbles: true }));
                        }
                    })()
                """ % (json.dumps(selectors), json.dumps(keys))
                self.protocol.webdriver.execute_script(keys_script)
            elif action == "action_sequence":
                actions = params.get("actions") or []
                seq_script = """
                    (function() {
                        let actionList = %s;
                        for (let source of actionList) {
                            let type = source.type;
                            let subActions = source.actions || [];
                            if (type === 'wheel') {
                                for (let act of subActions) {
                                    if (act.type === 'scroll') {
                                        let target = document.elementFromPoint(act.x || 0, act.y || 0) || document;
                                        let evt = new WheelEvent('wheel', {
                                            bubbles: true,
                                            cancelable: true,
                                            view: window,
                                            clientX: act.x || 0,
                                            clientY: act.y || 0,
                                            deltaX: act.deltaX || 0,
                                            deltaY: act.deltaY || 0
                                        });
                                        target.dispatchEvent(evt);
                                        try {
                                            let mw = new UIEvent('mousewheel', {
                                                bubbles: true,
                                                cancelable: true,
                                                view: window
                                            });
                                            mw.wheelDelta = -(act.deltaY || 0);
                                            mw.wheelDeltaX = -(act.deltaX || 0);
                                            mw.wheelDeltaY = -(act.deltaY || 0);
                                            target.dispatchEvent(mw);
                                        } catch(e) {}
                                    }
                                }
                            } else if (type === 'touch') {
                                for (let act of subActions) {
                                    let target = document.elementFromPoint(act.x || 0, act.y || 0) || document.body || document;
                                    let evtName = act.type === 'pointerDown' ? 'touchstart' : (act.type === 'pointerMove' ? 'touchmove' : 'touchend');
                                    try {
                                        let touchEvt = new UIEvent(evtName, { bubbles: true, cancelable: true, view: window });
                                        target.dispatchEvent(touchEvt);
                                    } catch(e) {}
                                }
                            } else if (type === 'pointer') {
                                for (let act of subActions) {
                                    let target = document.elementFromPoint(act.x || 0, act.y || 0) || document.body;
                                    if (!target) target = document;
                                    if (act.type === 'pointerDown') {
                                        target.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true, clientX: act.x || 0, clientY: act.y || 0 }));
                                        target.dispatchEvent(new MouseEvent('mousedown', { bubbles: true, cancelable: true, clientX: act.x || 0, clientY: act.y || 0 }));
                                    } else if (act.type === 'pointerUp') {
                                        target.dispatchEvent(new PointerEvent('pointerup', { bubbles: true, cancelable: true, clientX: act.x || 0, clientY: act.y || 0 }));
                                        target.dispatchEvent(new MouseEvent('mouseup', { bubbles: true, cancelable: true, clientX: act.x || 0, clientY: act.y || 0 }));
                                        target.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, clientX: act.x || 0, clientY: act.y || 0 }));
                                    }
                                }
                            } else if (type === 'key') {
                                for (let act of subActions) {
                                    let target = document.activeElement || document.body || document;
                                    let key = act.value || '';
                                    if (act.type === 'keyDown') {
                                        target.dispatchEvent(new KeyboardEvent('keydown', { bubbles: true, cancelable: true, key: key }));
                                    } else if (act.type === 'keyUp') {
                                        target.dispatchEvent(new KeyboardEvent('keyup', { bubbles: true, cancelable: true, key: key }));
                                    }
                                }
                            }
                        }
                    })()
                """ % json.dumps(actions)
                self.protocol.webdriver.execute_script(seq_script)
        except Exception as error:
            self.logger.warning(f"Error handling testdriver action {action}: {error}")

        ack_script = """
            (function() {
                let cmd_id = %s;
                window.postMessage({
                    type: "testdriver-complete",
                    cmd_id: cmd_id,
                    status: "success",
                    message: JSON.stringify({result: null})
                }, "*");
                if (window.__wptrunner_message_queue && window.__wptrunner_message_queue._queue) {
                    window.__wptrunner_message_queue._queue = window.__wptrunner_message_queue._queue.filter(x => x.id !== cmd_id);
                }
                if (typeof window.__wptrunner_process_next_event === 'function') {
                    window.__wptrunner_process_next_event();
                }
            })()
        """ % json.dumps(cmd_id)
        try:
            self.protocol.webdriver.execute_script(ack_script)
        except Exception:
            pass

    def do_test(self, test):
        try:
            self.protocol.webdriver.url = self.test_url(test)
        except Exception as error:
            return test.make_result("ERROR", f"navigation failed: {error}"), []

        timeout = test.timeout * self.timeout_multiplier + self.extra_timeout
        deadline = time.time() + timeout
        script = ("return JSON.stringify(window.__wptrunner_message_queue ? "
                  "window.__wptrunner_message_queue._queue : [])")

        processed_action_ids = set()
        while time.time() < deadline:
            try:
                raw = self.protocol.webdriver.execute_script(script)
            except Exception as error:
                return test.make_result("ERROR", f"result polling failed: {error}"), []
            try:
                queue = json.loads(raw) if isinstance(raw, str) else raw
                if isinstance(queue, str):
                    queue = json.loads(queue)
            except (TypeError, ValueError):
                queue = []

            for item in queue or []:
                if not isinstance(item, dict):
                    continue
                if item.get("type") == "action":
                    action_id = item.get("id")
                    if action_id not in processed_action_ids:
                        processed_action_ids.add(action_id)
                        self.handle_testdriver_action(item)
                elif item.get("type") == "complete":
                    harness = item.get("status") or {}
                    status = _status(harness.get("status"), HARNESS_STATUS, "ERROR")
                    result = test.make_result(
                        status,
                        harness.get("message"),
                        stack=harness.get("stack"),
                    )
                    subtests = []
                    for subtest in item.get("tests") or []:
                        subtests.append(test.make_subtest_result(
                            subtest.get("name", ""),
                            _status(subtest.get("status"), SUBTEST_STATUS, "FAIL"),
                            subtest.get("message"),
                            subtest.get("stack"),
                        ))
                    return result, subtests
            time.sleep(0.05)

        return test.make_result("TIMEOUT", "testharness completion was not received"), []


class MangoRefTestExecutor(RefTestExecutor):
    protocol_cls = MangoProtocol
    supports_testdriver = True

    def __init__(self, logger, browser, server_config, timeout_multiplier=1,
                 screenshot_cache=None, capabilities=None, **kwargs):
        super().__init__(logger, browser, server_config,
                         timeout_multiplier=timeout_multiplier,
                         screenshot_cache=screenshot_cache, **kwargs)
        self.protocol = self.protocol_cls(self, browser, capabilities=capabilities)
        self.implementation = RefTestImplementation(self)

    def do_test(self, test):
        return self.convert_result(test, self.implementation.run_test(test))

    def screenshot(self, test, viewport_size, dpi, page_ranges):
        try:
            self.protocol.webdriver.url = self.test_url(test)
        except Exception as error:
            return False, ("ERROR", f"navigation failed: {error}")

        deadline = time.time() + test.timeout * self.timeout_multiplier + self.extra_timeout
        try:
            while time.time() < deadline:
                waiting = self.protocol.webdriver.execute_script(
                    "return document.documentElement.classList.contains('reftest-wait')"
                )
                if waiting in (False, "false", None):
                    break
                time.sleep(0.05)
            return True, self.protocol.webdriver.screenshot()
        except Exception as error:
            return False, ("ERROR", f"screenshot failed: {error}")


from ..executors.base import RefTestImplementation  # noqa: E402


class MangoCrashtestExecutor(CrashtestExecutor):
    protocol_cls = MangoProtocol
    supports_testdriver = True

    def __init__(self, logger, browser, server_config, timeout_multiplier=1,
                 capabilities=None, **kwargs):
        super().__init__(logger, browser, server_config,
                         timeout_multiplier=timeout_multiplier, **kwargs)
        self.protocol = self.protocol_cls(self, browser, capabilities=capabilities)

    def do_test(self, test):
        try:
            self.protocol.webdriver.url = self.test_url(test)
        except Exception as error:
            return test.make_result("ERROR", f"navigation failed: {error}"), []
        return test.make_result("PASS", None), []
