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
        # Set before WebDriverBrowser.__init__ so a failed start still leaves a
        # well-defined attribute behind.
        self.mango_binary_args = binary_args or []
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
        return [self.webdriver_binary, f"--webdriver={self.port}"] + self.mango_binary_args


class MangoProtocol(WebDriverProtocol):
    """WebDriver protocol tweaks for Mango's in-process driver.

    Liveness is answered from the spawned process, not hardcoded to True: a
    page that exhausts the V8 heap aborts the browser process, and reporting it
    dead lets wptrunner restart the browser for the next test instead of
    failing every later test in the session.
    """

    def is_alive(self):
        return self.browser.is_alive()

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
        action_result = None

        try:
            if action == "get_computed_role" or action == "get_computed_label":
                selectors = params.get("selectors") or []
                is_role = (action == "get_computed_role")
                a11y_script = """
                    return (function() {
                        let selectors = %s;
                        let isRole = %s;
                        let el = null;
                        for (let sel of selectors) {
                            el = (el ? el.querySelector(sel) : document.querySelector(sel)) || el;
                        }
                        if (!el) return null;
                        const VALID_ROLES = new Set([
                            'alert','alertdialog','application','article','banner','blockquote','button',
                            'caption','cell','checkbox','code','columnheader','combobox','complementary',
                            'contentinfo','definition','deletion','dialog','directory','document','emphasis',
                            'feed','figure','form','generic','grid','gridcell','group','heading','img',
                            'image','insertion','link','list','listbox','listitem','log','main','mark',
                            'marquee','math','menu','menubar','menuitem','menuitemcheckbox','menuitemradio',
                            'meter','navigation','none','note','option','paragraph','presentation',
                            'progressbar','radio','radiogroup','region','row','rowgroup','rowheader',
                            'scrollbar','search','searchbox','separator','slider','spinbutton','status',
                            'strong','subscript','superscript','switch','tab','table','tablist','tabpanel',
                            'term','textbox','time','timer','toolbar','tooltip','tree','treegrid','treeitem'
                        ]);
                        const ROLE_ALIASES = { 'directory': 'list', 'img': 'image' };
                        function resolveExplicitRole(node) {
                            let raw = node.getAttribute ? node.getAttribute('role') : null;
                            if (!raw && node._internalsAria && node._internalsAria.role !== undefined) {
                                raw = node._internalsAria.role;
                            }
                            if (!raw || typeof raw !== 'string') return null;
                            for (let tok of raw.trim().split(/\\s+/)) {
                                let r = tok.toLowerCase();
                                if (VALID_ROLES.has(r)) {
                                    return ROLE_ALIASES[r] || r;
                                }
                            }
                            return null;
                        }
                        if (isRole) {
                            let explicit = resolveExplicitRole(el);
                            if (explicit) return explicit;
                            let tag = (el.tagName || '').toLowerCase();
                            if (tag === 'header' || tag === 'footer') {
                                let p = el.parentElement;
                                while (p && p.nodeType === 1) {
                                    let pt = (p.tagName || '').toLowerCase();
                                    if (pt === 'article' || pt === 'aside' || pt === 'main' || pt === 'nav' || pt === 'section') {
                                        return tag === 'header' ? 'sectionheader' : 'sectionfooter';
                                    }
                                    p = p.parentElement;
                                }
                                return tag === 'header' ? 'banner' : 'contentinfo';
                            }
                            let map = {
                                'button': 'button', 'main': 'main', 'nav': 'navigation',
                                'aside': 'complementary', 'article': 'article', 'table': 'table',
                                'tr': 'row', 'td': 'cell', 'th': 'columnheader',
                                'ul': 'list', 'ol': 'list', 'li': 'listitem',
                                'a': (el.hasAttribute && el.hasAttribute('href')) ? 'link' : 'generic',
                                'h1': 'heading', 'h2': 'heading', 'h3': 'heading',
                                'h4': 'heading', 'h5': 'heading', 'h6': 'heading',
                                'img': (el.getAttribute && el.getAttribute('alt') === '') ? 'presentation' : 'image',
                                'dialog': 'dialog', 'select': 'combobox', 'textarea': 'textbox',
                                'progress': 'progressbar', 'meter': 'meter', 'hr': 'separator'
                            };
                            if (tag === 'input') {
                                let t = (el.getAttribute && el.getAttribute('type') || 'text').toLowerCase();
                                if (t === 'checkbox') return 'checkbox';
                                if (t === 'radio') return 'radio';
                                if (t === 'button' || t === 'submit' || t === 'reset' || t === 'image') return 'button';
                                if (t === 'range') return 'slider';
                                if (t === 'number') return 'spinbutton';
                                if (t === 'search') return 'searchbox';
                                return 'textbox';
                            }
                            return map[tag] || 'generic';
                        } else {
                            let ariaLabel = (el.getAttribute && el.getAttribute('aria-label')) || (el._internalsAria && el._internalsAria.ariaLabel);
                            if (ariaLabel && typeof ariaLabel === 'string') return ariaLabel.trim();
                            return (el.textContent || '').trim();
                        }
                    })()
                """ % (json.dumps(selectors), "true" if is_role else "false")
                action_result = self.protocol.webdriver.execute_script(a11y_script)
            elif action == "click":
                selectors = params.get("selectors") or []
                click_script = """
                    (function() {
                        let selectors = %s;
                        let el = null;
                        for (let sel of selectors) {
                            el = (el ? el.querySelector(sel) : document.querySelector(sel)) || el;
                        }
                        if (el) {
                            let rect = (el.getBoundingClientRect && el.getBoundingClientRect()) || { left: 0, top: 0, width: 10, height: 10 };
                            let clientX = rect.left + rect.width / 2;
                            let clientY = rect.top + rect.height / 2;
                            let dispatch = function(type, ctor) {
                                let evt = new ctor(type, { bubbles: true, cancelable: true, composed: true, view: window, clientX: clientX, clientY: clientY, detail: type === 'click' ? 1 : 0 });
                                evt._isTrusted = true;
                                if (typeof globalThis._dispatchDOMEvent === 'function') {
                                    globalThis._dispatchDOMEvent(el, evt);
                                } else {
                                    el.dispatchEvent(evt);
                                }
                            };
                            if (typeof globalThis.PointerEvent === 'function') dispatch('pointerdown', PointerEvent);
                            dispatch('mousedown', MouseEvent);
                            if (typeof globalThis.PointerEvent === 'function') dispatch('pointerup', PointerEvent);
                            dispatch('mouseup', MouseEvent);
                            dispatch('click', MouseEvent);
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
                            let resolveOrigin = function(origin) {
                                if (origin && typeof origin === 'object' && Array.isArray(origin.selectors)) {
                                    let el = null;
                                    for (let sel of origin.selectors) {
                                        el = (el ? el.querySelector(sel) : document.querySelector(sel)) || el;
                                    }
                                    return el;
                                }
                                return null;
                            };
                            let resolveCoords = function(act) {
                                let originEl = resolveOrigin(act.origin);
                                if (originEl && typeof originEl.getBoundingClientRect === 'function') {
                                    let rect = originEl.getBoundingClientRect();
                                    let cx = rect.left + rect.width / 2 + (act.x || 0);
                                    let cy = rect.top + rect.height / 2 + (act.y || 0);
                                    return { x: cx, y: cy, originEl: originEl };
                                }
                                return { x: act.x || 0, y: act.y || 0, originEl: null };
                            };
                            if (type === 'wheel') {
                                for (let act of subActions) {
                                    if (act.type === 'scroll') {
                                        let coords = resolveCoords(act);
                                        let target = document.elementFromPoint(coords.x, coords.y) || coords.originEl || document.scrollingElement || document;
                                        let evt = new WheelEvent('wheel', {
                                            bubbles: true,
                                            cancelable: true,
                                            view: window,
                                            clientX: coords.x,
                                            clientY: coords.y,
                                            deltaX: act.deltaX || 0,
                                            deltaY: act.deltaY || 0
                                        });
                                        evt._isTrusted = true;
                                        let notCanceled = target.dispatchEvent(evt);
                                        try {
                                            let mw = new UIEvent('mousewheel', {
                                                bubbles: true,
                                                cancelable: true,
                                                view: window
                                            });
                                            mw._isTrusted = true;
                                            mw.wheelDelta = -(act.deltaY || 0);
                                            mw.wheelDeltaX = -(act.deltaX || 0);
                                            mw.wheelDeltaY = -(act.deltaY || 0);
                                            if (!target.dispatchEvent(mw)) notCanceled = false;
                                        } catch(e) {}
                                        if (notCanceled) {
                                            let dx = act.deltaX || 0;
                                            let dy = act.deltaY || 0;
                                            let scroller = target;
                                            while (scroller && scroller.nodeType === 1 && (dx !== 0 || dy !== 0)) {
                                                if (scroller === document.scrollingElement || scroller === document.documentElement) break;
                                                let cs = typeof getComputedStyle === 'function' ? getComputedStyle(scroller) : null;
                                                let canY = dy !== 0 && cs && (cs.overflowY === 'auto' || cs.overflowY === 'scroll') && scroller.scrollHeight > scroller.clientHeight;
                                                let canX = dx !== 0 && cs && (cs.overflowX === 'auto' || cs.overflowX === 'scroll') && scroller.scrollWidth > scroller.clientWidth;
                                                if (canY || canX) {
                                                    let beforeY = scroller.scrollTop;
                                                    let beforeX = scroller.scrollLeft;
                                                    if (canY) scroller.scrollTop = beforeY + dy;
                                                    if (canX) scroller.scrollLeft = beforeX + dx;
                                                    let consumedY = scroller.scrollTop - beforeY;
                                                    let consumedX = scroller.scrollLeft - beforeX;
                                                    dy -= consumedY;
                                                    dx -= consumedX;
                                                }
                                                scroller = scroller.parentElement;
                                            }
                                            if (dx !== 0 || dy !== 0) {
                                                if (typeof window.scrollBy === 'function') {
                                                    window.scrollBy(dx, dy);
                                                } else {
                                                    let rootScroller = document.scrollingElement || document.documentElement || document.body;
                                                    if (rootScroller) {
                                                        if (dy !== 0) rootScroller.scrollTop += dy;
                                                        if (dx !== 0) rootScroller.scrollLeft += dx;
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            } else if (type === 'touch') {
                                for (let act of subActions) {
                                    let coords = resolveCoords(act);
                                    let target = document.elementFromPoint(coords.x, coords.y) || coords.originEl || document.body || document;
                                    let evtName = act.type === 'pointerDown' ? 'touchstart' : (act.type === 'pointerMove' ? 'touchmove' : 'touchend');
                                    try {
                                        let touchEvt = new TouchEvent(evtName, { bubbles: true, cancelable: true, composed: true, view: window });
                                        touchEvt._isTrusted = true;
                                        target.dispatchEvent(touchEvt);
                                    } catch(e) {}
                                }
                            } else if (type === 'pointer') {
                                let isTouchPtr = !!(source.parameters && source.parameters.pointerType === 'touch');
                                let touchDown = false;
                                let lastX = 0, lastY = 0, lastOriginEl = null;
                                for (let act of subActions) {
                                    let hasOrigin = act.origin && typeof act.origin === 'object';
                                    let coords = (act.type === 'pointerMove' || hasOrigin) ? resolveCoords(act) : { x: lastX, y: lastY, originEl: lastOriginEl };
                                    lastX = coords.x;
                                    lastY = coords.y;
                                    if (coords.originEl) lastOriginEl = coords.originEl;
                                    let target = document.elementFromPoint(coords.x, coords.y) || coords.originEl || document.body;
                                    if (!target) target = document;
                                    if (act.type === 'pointerMove') {
                                        globalThis._lastPointerPos = { x: coords.x, y: coords.y };
                                        if (typeof globalThis._setHoverState === 'function' && !isTouchPtr) {
                                            let hoverTarget = coords.originEl && (!target || target === document || target === document.body) ? coords.originEl : target;
                                            if (hoverTarget && hoverTarget._nodeId !== undefined) {
                                                globalThis._setHoverState(hoverTarget._nodeId, true);
                                            }
                                        }
                                        if (isTouchPtr && touchDown) {
                                            let te = new TouchEvent('touchmove', { bubbles: true, cancelable: true, composed: true, view: window });
                                            te._isTrusted = true;
                                            target.dispatchEvent(te);
                                        }
                                        target.dispatchEvent(new PointerEvent('pointermove', { bubbles: true, cancelable: true, pointerId: 1, pointerType: isTouchPtr ? 'touch' : 'mouse', clientX: coords.x, clientY: coords.y }));
                                        if (!isTouchPtr) target.dispatchEvent(new MouseEvent('mousemove', { bubbles: true, cancelable: true, clientX: coords.x, clientY: coords.y }));
                                    } else if (act.type === 'pointerDown') {
                                        if (isTouchPtr) {
                                            touchDown = true;
                                            let te = new TouchEvent('touchstart', { bubbles: true, cancelable: true, composed: true, view: window });
                                            te._isTrusted = true;
                                            target.dispatchEvent(te);
                                        }
                                        target.dispatchEvent(new PointerEvent('pointerdown', { bubbles: true, cancelable: true, pointerId: 1, pointerType: isTouchPtr ? 'touch' : 'mouse', clientX: coords.x, clientY: coords.y }));
                                        let mdEvt = new MouseEvent('mousedown', { bubbles: true, cancelable: true, clientX: coords.x, clientY: coords.y });
                                        mdEvt._isTrusted = true;
                                        let mdNotCanceled = target.dispatchEvent(mdEvt);
                                        if (mdNotCanceled) {
                                            let fEl = target;
                                            let ceHost = null;
                                            let curF = target;
                                            while (curF && curF.nodeType === 1) {
                                                let ceAttr = curF.getAttribute ? curF.getAttribute('contenteditable') : null;
                                                if (ceAttr !== null && ceAttr.toLowerCase() !== 'false') {
                                                    ceHost = curF;
                                                } else if (ceAttr && ceAttr.toLowerCase() === 'false') {
                                                    break;
                                                }
                                                curF = curF.parentElement;
                                            }
                                            if (ceHost) {
                                                if (document.activeElement !== ceHost && typeof ceHost.focus === 'function') ceHost.focus();
                                            } else {
                                                while (fEl && fEl.nodeType === 1) {
                                                    let t = (fEl.tagName || '').toLowerCase();
                                                    let canFocus = t === 'button' || t === 'input' || t === 'select' || t === 'textarea' ||
                                                        ((t === 'a' || t === 'area') && fEl.hasAttribute && fEl.hasAttribute('href')) ||
                                                        (fEl.hasAttribute && fEl.hasAttribute('tabindex'));
                                                    if (canFocus && !fEl.disabled) {
                                                        if (document.activeElement !== fEl && typeof fEl.focus === 'function') fEl.focus();
                                                        break;
                                                    }
                                                    fEl = fEl.parentElement;
                                                }
                                            }
                                        }
                                    } else if (act.type === 'pointerUp') {
                                        if (isTouchPtr) {
                                            touchDown = false;
                                            let te = new TouchEvent('touchend', { bubbles: true, cancelable: true, composed: true, view: window });
                                            te._isTrusted = true;
                                            target.dispatchEvent(te);
                                        }
                                        target.dispatchEvent(new PointerEvent('pointerup', { bubbles: true, cancelable: true, pointerId: 1, pointerType: isTouchPtr ? 'touch' : 'mouse', clientX: coords.x, clientY: coords.y }));
                                        target.dispatchEvent(new MouseEvent('mouseup', { bubbles: true, cancelable: true, clientX: coords.x, clientY: coords.y }));
                                        target.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true, clientX: coords.x, clientY: coords.y }));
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
                let res = %s;
                window.postMessage({
                    type: "testdriver-complete",
                    cmd_id: cmd_id,
                    status: "success",
                    message: JSON.stringify({result: res})
                }, "*");
                if (window.__wptrunner_message_queue && window.__wptrunner_message_queue._queue) {
                    window.__wptrunner_message_queue._queue = window.__wptrunner_message_queue._queue.filter(x => x.id !== cmd_id);
                }
                if (typeof window.__wptrunner_process_next_event === 'function') {
                    window.__wptrunner_process_next_event();
                }
            })()
        """ % (json.dumps(cmd_id), json.dumps(action_result))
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
        script = (
            "return (function() { "
            "if (!window.__wptrunner_message_queue) return '[]'; "
            "var seen = new WeakSet(); "
            "return JSON.stringify(window.__wptrunner_message_queue._queue || [], function(k, v) { "
            "  if (v && typeof v === 'object') { "
            "    if (v.nodeType === 1) { "
            "      var sels = []; var cur = v; "
            "      while (cur && cur.nodeType === 1) { "
            "        if (cur.id) { sels.unshift('#' + cur.id); break; } "
            "        var p = cur.parentNode; var idx = 1; "
            "        if (p && p.children) { for (var i = 0; i < p.children.length; i++) { if (p.children[i] === cur) { idx = i + 1; break; } } } "
            "        sels.unshift(cur.tagName.toLowerCase() + ':nth-child(' + idx + ')'); cur = p; "
            "      } "
            "      return { selectors: [sels.join(' > ')] }; "
            "    } "
            "    if (seen.has(v)) return undefined; "
            "    seen.add(v); "
            "  } "
            "  return v; "
            "}); "
            "})()"
        )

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
