import { describe, expect, test } from "@kedo/test";

describe("AbortSignal", () => {
    test("not aborted by default", () => {
        const signal = new AbortController().signal;
        expect(signal.aborted).toBeFalsy();
        expect(signal.reason).toBeUndefined();
    });

    test("AbortSignal.abort() with reason", () => {
        const signal = AbortSignal.abort("Test abort reason");
        expect(signal.aborted).toBeTruthy();
        expect(signal.reason).toBe("Test abort reason");
    });

    test("AbortSignal.timeout() not aborted immediately", () => {
        const signal = AbortSignal.timeout(10);
        expect(signal.aborted).toBeFalsy();
    });

    test("AbortSignal.timeout() aborts after delay", async () => {
        const signal = AbortSignal.timeout(10);

        await new Promise((resolve) => setTimeout(resolve, 20));

        expect(signal.aborted).toBeTruthy();
        expect(signal.reason instanceof DOMException).toBeTruthy();
        expect(signal.reason.name).toBe("TimeoutError");
    });

    test("AbortSignal.any() with already aborted signal", () => {
        const signal1 = new AbortController().signal;
        const signal2 = AbortSignal.abort("Test abort reason");
        const signalAny = AbortSignal.any([signal1, signal2]);

        expect(signalAny.aborted).toBeTruthy();
        expect(signalAny.reason).toBe(signal2.reason);
    });
});

describe("AbortController", () => {
    test("abort() sets signal state", () => {
        const controller = new AbortController();
        const signal = controller.signal;

        controller.abort("Controller abort reason");

        expect(signal.aborted).toBeTruthy();
        expect(signal.reason).toBe("Controller abort reason");
    });

    test("signal is an AbortSignal instance", () => {
        const controller = new AbortController();
        expect(controller.signal instanceof AbortSignal).toBeTruthy();
    });

    test("dependent behavior with AbortSignal.any()", () => {
        const controller1 = new AbortController();
        const controller2 = new AbortController();
        const signal = AbortSignal.any([controller1.signal, controller2.signal]);

        expect(signal.aborted).toBeFalsy();

        controller1.abort("Abort by controller1");
        expect(signal.aborted).toBeTruthy();
        expect(signal.reason).toBe("Abort by controller1");
    });

    test("any() with timeout", async () => {
        const controller1 = new AbortController();
        const signal2 = AbortSignal.timeout(10);
        const signal = AbortSignal.any([controller1.signal, signal2]);

        expect(signal.aborted).toBeFalsy();

        await new Promise((resolve) => setTimeout(resolve, 20));

        expect(signal.aborted).toBeTruthy();
        expect(signal.reason instanceof DOMException).toBeTruthy();
        expect(signal.reason.name).toBe("TimeoutError");
    });

    test("onabort event listener fires", () => {
        const controller = new AbortController();
        const signal = controller.signal;
        let abortEventFired = false;

        signal.onabort = () => {
            abortEventFired = true;
        };

        controller.abort();
        expect(abortEventFired).toBeTruthy();
    });
});
