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
        });

        test("default method is GET", () => {
            const request = new Request("http://kevin/", {
                headers: { "test-header": "value" },
            });
            expect(request.method).toBe("GET");
        });

        test("throws TypeError for empty URL", () => {
            expect(() => new Request("", { method: "POST" })).toThrow();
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
