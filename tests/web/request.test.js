import { ReadableStream } from "@kedo/stream";
import { describe, expect, test } from "@kedo/test";

describe("Request", () => {
    describe("constructor", () => {
        test("basic properties", () => {
            const url = "https://example.com/";
            const request = new Request(url, { method: "GET" });

            expect(request.url).toBe(url);
            expect(request.method).toBe("GET");
            expect(request.headers instanceof Headers).toBeTruthy();
            expect(request.credentials).toBe("same-origin");
        });

        test("method normalization", () => {
            const request = new Request("https://example.com", { method: "get" });
            expect(request.method).toBe("GET");
            expect(
                new Request("https://example.com", { method: "Put" }).method,
            ).toBe("PUT");
            expect(
                new Request("https://example.com", { method: "patCh" }).method,
            ).toBe("patCh");
            expect(
                new Request("https://example.com", { method: "REPORT" })
                    .method,
            ).toBe("REPORT");
        });

        test("method option is validated", () => {
            expect(() =>
                new Request("https://example.com", { method: "IN VALID" }),
            ).toThrow();
            expect(() =>
                new Request("https://example.com", { method: "TRACE" }),
            ).toThrow();
            expect(() =>
                new Request("https://example.com", { method: "connect" }),
            ).toThrow();
            expect(() =>
                new Request("https://example.com", {
                    mode: "no-cors",
                    method: "PUT",
                }),
            ).toThrow();
            expect(
                new Request("https://example.com", {
                    mode: "no-cors",
                    method: "POST",
                }).method,
            ).toBe("POST");
        });

        test("default method is GET", () => {
            const request = new Request("http://kevin/", {
                headers: { "test-header": "value" },
            });
            expect(request.method).toBe("GET");
        });

        test("redirect option is validated", () => {
            expect(
                new Request("https://example.com", { redirect: "manual" })
                    .redirect,
            ).toBe("manual");
            expect(() =>
                new Request("https://example.com", {
                    redirect: "invalid",
                }),
            ).toThrow();
        });

        test("keepalive option is boolean-coerced", () => {
            expect(new Request("https://example.com").keepalive).toBeFalsy();
            expect(
                new Request("https://example.com", { keepalive: 1 }).keepalive,
            ).toBeTruthy();
            expect(
                new Request("https://example.com", { keepalive: 0 }).keepalive,
            ).toBeFalsy();
        });

        test("mode option is validated", () => {
            expect(
                new Request("https://example.com", { mode: "same-origin" })
                    .mode,
            ).toBe("same-origin");
            expect(() =>
                new Request("https://example.com", { mode: "navigate" }),
            ).toThrow();
            expect(() =>
                new Request("https://example.com", { mode: "invalid" }),
            ).toThrow();
        });

        test("cache option is validated", () => {
            expect(
                new Request("https://example.com", {
                    mode: "same-origin",
                    cache: "only-if-cached",
                }).cache,
            ).toBe("only-if-cached");
            expect(() =>
                new Request("https://example.com", { cache: "invalid" }),
            ).toThrow();
            expect(() =>
                new Request("https://example.com", {
                    mode: "cors",
                    cache: "only-if-cached",
                }),
            ).toThrow();
        });

        test("referrer option is validated and reflected", () => {
            expect(new Request("https://example.com").referrer).toBe(
                "about:client",
            );
            expect(
                new Request("https://example.com", {
                    referrer: "https://referrer.example/path#fragment",
                }).referrer,
            ).toBe("https://referrer.example/path#fragment");
            expect(
                new Request("https://example.com", {
                    referrer: "about:client",
                }).referrer,
            ).toBe("about:client");
            expect(
                new Request("https://example.com", { referrer: "" }).referrer,
            ).toBe("");
            expect(() =>
                new Request("https://example.com", {
                    referrer: "http://:not a valid URL",
                }),
            ).toThrow();
        });

        test("referrerPolicy option is validated and reflected", () => {
            expect(new Request("https://example.com").referrerPolicy).toBe("");
            expect(
                new Request("https://example.com", {
                    referrerPolicy: "strict-origin-when-cross-origin",
                }).referrerPolicy,
            ).toBe("strict-origin-when-cross-origin");
            expect(() =>
                new Request("https://example.com", {
                    referrerPolicy: "invalid",
                }),
            ).toThrow();
        });

        test("integrity option is reflected", () => {
            expect(new Request("https://example.com").integrity).toBe("");
            expect(
                new Request("https://example.com", {
                    integrity: "sha256-test",
                }).integrity,
            ).toBe("sha256-test");
        });

        test("window option only allows null", () => {
            expect(
                new Request("https://example.com", { window: null }).url,
            ).toBe("https://example.com/");
            expect(() =>
                new Request("https://example.com", {
                    window: "http://test.url",
                }),
            ).toThrow();
        });

        test("throws TypeError for empty URL", () => {
            expect(() => new Request("", { method: "POST" })).toThrow();
        });

        test("throws TypeError for URL credentials", () => {
            expect(() => new Request("https://user:pass@example.com")).toThrow();
        });
    });

    describe("request arguments", () => {
        test("body, method, headers and url", async () => {
            const req = new Request("http://kevin/", {
                body: "my test body",
                method: "POST",
                headers: { "test-header": "value" },
            });

            expect(await req.text()).toBe("my test body");
            expect(req.method).toBe("POST");
            expect(req.headers.get("test-header")).toBe("value");
            expect(req.url).toBe("http://kevin/");
        });
    });

    describe("clone", () => {
        test("clone copies metadata, headers, and byte body", async () => {
            const request = new Request("https://example.com/path", {
                body: "Request body",
                method: "POST",
                headers: { "test-header": "value" },
                referrer: "https://referrer.example/",
                referrerPolicy: "origin",
                mode: "same-origin",
                credentials: "include",
                cache: "no-cache",
                redirect: "error",
                integrity: "sha256-test",
            });

            const clone = request.clone();

            expect(clone.url).toBe("https://example.com/path");
            expect(clone.method).toBe("POST");
            expect(clone.referrer).toBe("https://referrer.example/");
            expect(clone.referrerPolicy).toBe("origin");
            expect(clone.mode).toBe("same-origin");
            expect(clone.credentials).toBe("include");
            expect(clone.cache).toBe("no-cache");
            expect(clone.redirect).toBe("error");
            expect(clone.integrity).toBe("sha256-test");
            expect(clone.headers.get("test-header")).toBe("value");

            request.headers.delete("test-header");
            expect(clone.headers.get("test-header")).toBe("value");
            clone.headers.set("clone-header", "clone");
            expect(request.headers.get("clone-header")).toBe(null);

            expect(await request.text()).toBe("Request body");
            expect(await clone.text()).toBe("Request body");
        });

        test("clone copies null body", () => {
            const request = new Request("https://example.com");
            const clone = request.clone();

            expect(clone.url).toBe("https://example.com/");
            expect(clone.body).toBe(null);
            expect(clone.bodyUsed).toBeFalsy();
        });

        test("clone tees ReadableStream body", async () => {
            const stream = new ReadableStream({
                start(controller) {
                    controller.enqueue(new TextEncoder().encode("Stream body"));
                    controller.close();
                },
            });
            const request = new Request("https://example.com", {
                body: stream,
                method: "POST",
            });

            const clone = request.clone();

            expect(request.bodyUsed).toBeFalsy();
            expect(clone.bodyUsed).toBeFalsy();
            expect(request.body).not.toBe(clone.body);
            expect(await request.text()).toBe("Stream body");
            expect(await clone.text()).toBe("Stream body");
        });

        test("clone rejects disturbed body", async () => {
            const request = new Request("https://example.com", {
                body: "Request body",
                method: "POST",
            });

            await request.text();
            expect(() => request.clone()).toThrow();
        });

        test("clone rejects locked stream body", () => {
            const stream = new ReadableStream({
                start(controller) {
                    controller.enqueue(new TextEncoder().encode("Stream body"));
                },
            });
            const request = new Request("https://example.com", {
                body: stream,
                method: "POST",
            });
            const reader = request.body.getReader();

            expect(() => request.clone()).toThrow();
            reader.releaseLock();
        });
    });

    describe("body methods", () => {
        test("text()", async () => {
            const body = JSON.stringify({ foo: "bar" });
            const request = new Request("https://example.com", {
                method: "POST",
                body,
                headers: new Headers({ "Content-Type": "application/json" }),
            });

            const text = await request.text();
            expect(text).toBe(body);
            expect(request.headers.get("content-type")).toBe("application/json");
        });

        test("json()", async () => {
            const jsonBody = { foo: "bar", baz: 42 };
            const request = new Request("https://example.com/path", {
                method: "POST",
                body: JSON.stringify(jsonBody),
                headers: { "Content-Type": "application/json" },
            });

            expect(request.headers.get("Content-Type")).toBe("application/json");
            expect(request.bodyUsed).toBeFalsy();

            const parsed = await request.json();
            expect(parsed).toEqual(jsonBody);
            expect(request.bodyUsed).toBeTruthy();
        });

        test("bytes()", async () => {
            const byteArray = new Uint8Array([1, 2, 3, 4, 5]);
            const request = new Request("https://example.com/path", {
                method: "POST",
                body: byteArray,
            });

            const result = await request.bytes();
            expect(result).toEqual(byteArray);
        });

        test("arrayBuffer()", async () => {
            const buffer = new Uint8Array([1, 2, 3, 4, 5]);
            const request = new Request("https://example.com/path", {
                method: "POST",
                body: buffer,
            });

            const result = await request.arrayBuffer();
            expect(result.byteLength).toBe(buffer.byteLength);
            expect(new Uint8Array(result)).toEqual(new Uint8Array(buffer));
        });
    });

    describe("URLSearchParams body", () => {
        test("URLSearchParams as body", async () => {
            const searchParams = new URLSearchParams({ foo: "bar", baz: "qux" });
            const request = new Request("https://example.com/path", {
                method: "POST",
                body: searchParams,
            });

            const bodyText = await request.text();
            expect(bodyText).toBe(searchParams.toString());
            expect(request.headers.get("Content-Type")).toBe(
                "application/x-www-form-urlencoded;charset=UTF-8"
            );
        });

        test("empty URLSearchParams as body", async () => {
            const searchParams = new URLSearchParams();
            const request = new Request("https://example.com/path", {
                method: "POST",
                body: searchParams,
            });

            const bodyText = await request.text();
            expect(bodyText).toBe("");
            expect(request.headers.get("Content-Type")).toBe(
                "application/x-www-form-urlencoded;charset=UTF-8"
            );
        });
    });

    describe("body property", () => {
        test("keepalive rejects ReadableStream body", () => {
            const stream = new ReadableStream({ start() {} });
            expect(
                () =>
                    new Request("https://example.com/path", {
                        method: "POST",
                        body: stream,
                        keepalive: true,
                    }),
            ).toThrow();
        });

        test("body is a ReadableStream", async () => {
            const text = "Hello, world!";
            const request = new Request("https://example.com/path", {
                method: "POST",
                body: text,
            });

            expect(request.body instanceof ReadableStream).toBeTruthy();

            for await (const chunk of request.body) {
                expect(new TextDecoder().decode(chunk)).toBe(text);
            }
        });
    });
});
