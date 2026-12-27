import { describe, expect, test } from "@kedo/test";

describe("Headers", () => {
    describe("basic operations", () => {
        test("new Headers is empty", () => {
            const headers = new Headers();
            expect([...headers].length).toBe(0);
        });

        test("append headers", () => {
            const headers = new Headers();
            headers.append("Content-Type", "application/json");
            headers.append("X-Custom-Header", "CustomValue");
            expect(headers.get("Content-Type")).toBe("application/json");
            expect(headers.get("X-Custom-Header")).toBe("CustomValue");
        });

        test("get returns null for missing header", () => {
            const headers = new Headers();
            expect(headers.get("Non-Existent")).toBeNull();
        });

        test("set overwrites header", () => {
            const headers = new Headers();
            headers.append("Content-Type", "application/json");
            headers.set("Content-Type", "text/plain");
            expect(headers.get("Content-Type")).toBe("text/plain");
        });

        test("set adds missing header", () => {
            const headers = new Headers();
            headers.set("X-New-Header", "value");
            expect(headers.get("x-new-header")).toBe("value");
        });

        test("allows empty header values", () => {
            const headers = new Headers();
            headers.set("X-Empty", "");
            expect(headers.get("x-empty")).toBe("");
        });

        test("constructor combines names case-insensitively", () => {
            const headers = new Headers([
                ["Content-Type", "text/plain"],
                ["content-type", "charset=utf-8"],
            ]);
            expect(headers.get("content-type")).toBe(
                "text/plain, charset=utf-8",
            );
            expect([...headers].length).toBe(1);
        });

        test("delete removes header", () => {
            const headers = new Headers();
            headers.append("X-Custom-Header", "CustomValue");
            headers.delete("X-Custom-Header");
            expect(headers.has("X-Custom-Header")).toBeFalsy();
        });

        test("has checks existence", () => {
            const headers = new Headers();
            headers.append("Content-Type", "application/json");
            expect(headers.has("Content-Type")).toBeTruthy();
            expect(headers.has("Non-Existent")).toBeFalsy();
        });
    });

    describe("iteration", () => {
        test("forEach iterates entries", () => {
            const headers = new Headers();
            headers.append("Content-Type", "text/plain");
            headers.append("X-Test", "value");

            const result = [];
            headers.forEach((value, name) => {
                result.push([name, value]);
            });
            expect(result.length).toBe(2);
        });

        test("for..of iteration", () => {
            const headers = new Headers();
            headers.append("Content-Type", "text/plain");

            const entries = [];
            for (const [name, value] of headers) {
                entries.push([name, value]);
            }
            expect(entries.length).toBe(1);
            expect(entries[0][0]).toBe("content-type");
            expect(entries[0][1]).toBe("text/plain");
        });

        test("entries(), keys(), values()", () => {
            const headers = new Headers();
            headers.append("Content-Type", "text/plain");

            expect([...headers.entries()].length).toBe(1);
            expect([...headers.keys()].length).toBe(1);
            expect([...headers.values()].length).toBe(1);
        });
    });

    describe("Set-Cookie handling", () => {
        test("getSetCookie returns array", () => {
            const headers = new Headers();
            headers.append("Set-Cookie", "sessionId=abc123");
            const cookies = headers.getSetCookie();
            expect(cookies.length).toBe(1);
        });

        test("set overwrites Set-Cookie", () => {
            const headers = new Headers();
            headers.append("Set-Cookie", "sessionId=abc123");
            headers.set("Set-Cookie", "sessionId=xyz789");
            const cookies = headers.getSetCookie();
            expect(cookies.length).toBe(1);
        });

        test("constructor preserves separate Set-Cookie values", () => {
            const headers = new Headers([
                ["Set-Cookie", "a=1"],
                ["set-cookie", "b=2"],
            ]);
            expect(headers.getSetCookie().length).toBe(2);
        });
    });

    describe("validation", () => {
        test("rejects invalid header values", () => {
            const headers = new Headers();
            expect(() => headers.append("Invalid-Header", "Invalid Value\x00")).toThrow();
        });

        test("rejects invalid header names", () => {
            const headers = new Headers();
            expect(() => headers.append("Invalid-Header-Ñame!", "ValidValue")).toThrow();
        });
    });
});
