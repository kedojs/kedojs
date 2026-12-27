import assertModule, {
    AssertionError,
    isArray,
    ok,
    rejects,
    strictEqual,
    throws,
} from "@kedo/assert";
import { IterableWeakSet, Queue } from "@kedo/ds";
import {
    Event,
    EventEmitter,
    EventTarget,
    type EventListener,
} from "@kedo/events";
import { readDir, readDirSync, readFile, remove, writeFile } from "@kedo/fs";
import { ReadableStream } from "@kedo/stream";
import { describe, expect, test } from "@kedo/test";
import {
    assert as runtimeAssert,
    asyncOp,
    Deferred,
    getIterator,
    getTag,
    isArrayBuffer,
    isDataView,
    isObject,
    isPrototypeOf,
    isTypedArray,
    promisify,
} from "@kedo/utils";
import {
    fetch,
    Headers,
    Request,
    Response,
    serve,
    TextDecoder,
    TextEncoder,
    URL,
    URLSearchParams,
} from "@kedo/web";

const encoder = new TextEncoder();
const decoder = new TextDecoder("utf-8", { fatal: false });
const encoded: Uint8Array = encoder.encode("hello");
const decoded: string = decoder.decode(encoded);

const assertionError = new AssertionError({
    message: "expected mismatch",
    actual: 1,
    expected: 2,
    operator: "strictEqual",
    path: "value",
});
ok(true);
assertModule.deepStrictEqual({ value: 1 }, { value: 1 });
strictEqual("ready", "ready");
throws(() => {
    throw new Error("expected");
}, Error);
const rejection: Promise<void> = rejects(async () => {
    throw new Error("expected");
}, Error);
const maybeArray: unknown = [1, 2, 3];
isArray<number>(maybeArray);
const assertedArrayValue: number = maybeArray[0];

const event = new Event("ready", { cancelable: true });
const eventStamp: number = event.timeStamp;
const eventPhase: number = event.eventPhase;
const eventTarget = new EventTarget();
const uncaughtListenerException: string =
    EventTarget.uncaughtListenerException;
const legacyUncaughtListenerException: string =
    EventTarget.uncaghtListernerException;
const eventListener: EventListener = (incoming) => {
    const incomingStamp: number = incoming.timeStamp;
    void incomingStamp;
};
eventTarget.addEventListener("ready", eventListener);
const dispatchResult: boolean = eventTarget.dispatchEvent(event);
eventTarget.removeEventListener("ready", eventListener);
const currentTarget: EventTarget | null = event.currentTarget;

const emitter = new EventEmitter();
const chainedEmitter: EventEmitter = emitter
    .on("ready", (value: string) => {
        void value;
    })
    .once(Symbol.for("ready"), () => {});
const emitted: boolean = emitter.emit("ready", "payload");
const listenerCount: number = emitter.listenerCount("ready");
const eventNames: Array<string | symbol> = emitter.eventNames();
const maxListeners: number = emitter.getMaxListeners();
const setMaxListenersResult: void = emitter.setMaxListeners(maxListeners + 1);
const removeAllListenersResult: void = emitter.removeAllListeners("ready");
const errorMonitor: symbol = EventEmitter.errorMonitor;
const errorEvent: string = EventEmitter.errorEvent;

runtimeAssert(isObject({ value: 1 }));
const prototypeMatch: boolean = isPrototypeOf([], Array.prototype);
const buffer = new ArrayBuffer(4);
const view = new DataView(buffer);
const arrayBufferCheck: boolean = isArrayBuffer(buffer);
const dataViewCheck: boolean = isDataView(view);
const typedArrayCheck: boolean = isTypedArray(encoded);
if (isTypedArray(encoded)) {
    const typedArrayByteLength: number = encoded.byteLength;
    void typedArrayByteLength;
}
const tag: any = getTag(buffer);
const iterator = getIterator([1, 2]);
const iteratorResult:
    | IteratorResult<any>
    | Promise<IteratorResult<any>> = iterator.next();
const deferred = new Deferred<string>();
const deferredPromise: Promise<string> = deferred.promise;
deferred.resolve("done");
const promisifiedRead = promisify<string>(
    (callback?: (err: Error | null, result: string) => void) => {
        callback?.(null, "done");
    },
);
const promisifiedResult: Promise<string> = promisifiedRead();
const asyncResult: Promise<number> = asyncOp<number, [number]>(
    (value, callback) => callback(null, value + 1),
    1,
);

const queue = new Queue<number>();
queue.enqueue(1);
const queuedValue: number = queue.dequeue();
const queueSize: number = queue.size;
const weakSet = new IterableWeakSet<object>();
const weakSetValue = {};
const chainedWeakSet: IterableWeakSet<object> = weakSet.add(weakSetValue);
const weakSetHas: boolean = weakSet.has(weakSetValue);
const weakSetSize: number = weakSet.size();
const weakSetIterator: Iterator<object> = weakSet[Symbol.iterator]();

const url = new URL("https://example.com/path?first=1");
url.searchParams.append("second", "2");
const params = new URLSearchParams(url.searchParams.toString());
const first: string | null = params.get("first");

const stream = new ReadableStream({
    start(controller) {
        controller.enqueue(encoded);
        controller.close();
    },
});
const [streamBranch1, streamBranch2] = stream.tee();
const streamRead = streamBranch1.getReader().read();
const streamReadPromise: Promise<ReadableStreamReadResult<any>> = streamRead;

const headers = new Headers({ "x-test": "value" });
headers.set("x-empty", "");
const headerEntries: IterableIterator<[string, string]> = headers.entries();

const request = new Request(url.href, {
    method: "POST",
    body: streamBranch2,
    headers,
    referrer: "https://referrer.example/",
    referrerPolicy: "origin",
    mode: "same-origin",
    credentials: "include",
    cache: "no-cache",
    redirect: "error",
    integrity: "sha256-test",
    keepalive: false,
    duplex: "half",
    window: null,
});
const requestClone: Request = request.clone();
const requestBody: ReadableStream | null = requestClone.body;
const requestUsed: boolean = requestClone.bodyUsed;
const requestText: Promise<string> = requestClone.text();
const requestBytes: Promise<Uint8Array> = requestClone.bytes();
const requestPolicy: ReferrerPolicy = requestClone.referrerPolicy;

const response = new Response(encoded, {
    status: 201,
    statusText: "Created",
    headers: { "content-type": "application/octet-stream" },
});
const responseClone: Response = response.clone();
const responseBody: ReadableStream | null = responseClone.body;
const responseUsed: boolean = responseClone.bodyUsed;
const responseBytes: Promise<Uint8Array> = responseClone.bytes();
const jsonResponse: Response = Response.json({ decoded, first });
const redirectResponse: Response = Response.redirect("https://example.com/");

const fetched: Promise<Response> = fetch(request, { signal: request.signal });

serve({
    hostname: "127.0.0.1",
    port: 0,
    onListen(info) {
        const hostname: string = info.hostname;
        const port: number = info.port;
        void hostname;
        void port;
    },
    onError(error) {
        return new Response(String(error), { status: 500 });
    },
    handler(incoming) {
        return Promise.resolve(new Response(incoming.url));
    },
});
const serveResult: void = serve((incoming) => new Response(incoming.method));
const tlsServeResult: void = serve({
    keyFormat: "pem",
    key: "-----BEGIN PRIVATE KEY-----\n...\n-----END PRIVATE KEY-----",
    cert: "-----BEGIN CERTIFICATE-----\n...\n-----END CERTIFICATE-----",
    handler(incoming) {
        return new Response(incoming.url);
    },
});

const fileText: Promise<string> = readFile("tests/filesystem/example.txt");
const dirEntries = await readDir("tests/filesystem");
const firstEntryName: string | undefined = dirEntries[0]?.name;
const syncEntries = readDirSync("tests/filesystem");
const syncEntryIsDir: boolean | undefined = syncEntries[0]?.isDir;
await writeFile("tests/filesystem/type-fixture.txt", "fixture");
await remove("tests/filesystem/type-fixture.txt");

describe("types", () => {
    test("public declarations compile", () => {
        expect(assertionError.name).toBe("AssertionError");
        expect(rejection).toBeDefined();
        expect(assertedArrayValue).toBe(1);
        expect(eventStamp).toBeDefined();
        expect(eventPhase).toBe(0);
        expect(uncaughtListenerException).toBeDefined();
        expect(legacyUncaughtListenerException).toBeDefined();
        expect(dispatchResult).toBeTruthy();
        expect(currentTarget).toBeNull();
        expect(chainedEmitter).toBeDefined();
        expect(emitted).toBeTruthy();
        expect(listenerCount).toBeDefined();
        expect(eventNames).toBeDefined();
        expect(setMaxListenersResult).toBeUndefined();
        expect(removeAllListenersResult).toBeUndefined();
        expect(errorMonitor).toBeDefined();
        expect(errorEvent).toBe("error");
        expect(prototypeMatch).toBeTruthy();
        expect(arrayBufferCheck).toBeTruthy();
        expect(dataViewCheck).toBeTruthy();
        expect(typedArrayCheck).toBeTruthy();
        expect(tag).toBeDefined();
        expect(iteratorResult).toBeDefined();
        expect(deferredPromise).toBeDefined();
        expect(promisifiedResult).toBeDefined();
        expect(asyncResult).toBeDefined();
        expect(queuedValue).toBe(1);
        expect(queueSize).toBe(0);
        expect(chainedWeakSet).toBeDefined();
        expect(weakSetHas).toBeTruthy();
        expect(weakSetSize).toBeDefined();
        expect(weakSetIterator).toBeDefined();
        expect(requestUsed).toBeFalsy();
        expect(responseUsed).toBeFalsy();
        expect(headerEntries).toBeDefined();
        expect(streamReadPromise).toBeDefined();
        expect(requestBody).toBeDefined();
        expect(responseBody).toBeDefined();
        expect(requestText).toBeDefined();
        expect(requestBytes).toBeDefined();
        expect(responseBytes).toBeDefined();
        expect(jsonResponse).toBeDefined();
        expect(redirectResponse).toBeDefined();
        expect(fetched).toBeDefined();
        expect(serveResult).toBeUndefined();
        expect(tlsServeResult).toBeUndefined();
        expect(fileText).toBeDefined();
        expect(firstEntryName).toBeDefined();
        expect(syncEntryIsDir).toBeDefined();
        expect(requestPolicy).toBe("origin");
    });
});

// @ts-expect-error RequestInit.window only accepts null.
new Request("https://example.com/", { window: {} });

// @ts-expect-error RequestInit.referrerPolicy is an enum.
new Request("https://example.com/", { referrerPolicy: "invalid-policy" });

// @ts-expect-error onListen.port is numeric, not a string.
serve({ onListen(info) { const port: string = info.port; void port; } });

// @ts-expect-error Response.redirect status must be numeric.
Response.redirect("https://example.com/", "302");

serve({
    // @ts-expect-error DER string server TLS is intentionally unsupported.
    keyFormat: "der",
    key: "der-key",
    cert: "der-cert",
    handler(incoming) {
        return new Response(incoming.url);
    },
});
