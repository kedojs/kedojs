import { describe, expect, test } from "@kedo/test";

describe("URLSearchParams", () => {
  describe("Initialization", () => {
    test("from string", () => {
      const params = new URLSearchParams("key1=value1&key2=value2");
      expect(params.toString()).toBe("key1=value1&key2=value2");
    });

    test("from array of pairs", () => {
      const params = new URLSearchParams([
        ["key1", "value1"],
        ["key2", "value2"],
      ]);
      expect(params.toString()).toBe("key1=value1&key2=value2");
    });

    test("from record object", () => {
      const params = new URLSearchParams({ key1: "value1", key2: "value2" });
      expect(params.toString()).toBe("key1=value1&key2=value2");
    });

    test("with leading question mark", () => {
      const params = new URLSearchParams("?query=value");
      expect(params.has("query")).toBe(true);
    });

    test("empty value key", () => {
      const params = new URLSearchParams("foo=&bar=baz");
      expect(params.get("foo")).toBe("");
    });

    test("key without equals sign", () => {
      const params = new URLSearchParams("foo&bar=baz");
      expect(params.get("foo")).toBe("");
      expect(params.toString()).toBe("foo=&bar=baz");
    });

    test("does not parse full URLs as URL", () => {
      const params = new URLSearchParams("http://example.com/search?query=%40");
      expect(params.has("query")).toBe(false);
      expect(params.has("http://example.com/search?query")).toBe(true);
      expect(params.get("http://example.com/search?query")).toBe("@");
    });
  });

  describe("append", () => {
    test("appends multiple values for same key", () => {
      const params = new URLSearchParams();
      params.append("key1", "value1");
      params.append("key1", "value2");
      expect(params.getAll("key1")).toEqual(["value1", "value2"]);
    });

    test("appends to existing params", () => {
      const params = new URLSearchParams("q=URLUtils.searchParams&topic=api");
      params.append("topic", "webdev");
      expect(params.toString()).toBe(
        "q=URLUtils.searchParams&topic=api&topic=webdev",
      );
    });
  });

  describe("delete", () => {
    test("removes all values for a key", () => {
      const params = new URLSearchParams("key1=value1&key2=value2&key1=value3");
      params.delete("key1");
      expect(params.toString()).toBe("key2=value2");
    });

    test("delete after append/set cycle", () => {
      const params = new URLSearchParams("q=URLUtils.searchParams&topic=api");
      params.append("topic", "webdev");
      params.set("topic", "More webdev");
      params.delete("topic");
      expect(params.toString()).toBe("q=URLUtils.searchParams");
    });
  });

  describe("get", () => {
    test("returns first value for key", () => {
      const params = new URLSearchParams("key1=value1&key2=value2");
      expect(params.get("key1")).toBe("value1");
    });

    test("returns null for non-existing key", () => {
      const params = new URLSearchParams("q=URLUtils.searchParams");
      expect(params.get("foo")).toBe(null);
    });

    test("returns first value when multiple exist", () => {
      const params = new URLSearchParams("foo=bar&foo=baz");
      expect(params.get("foo")).toBe("bar");
    });
  });

  describe("getAll", () => {
    test("returns all values for key", () => {
      const params = new URLSearchParams("key1=value1&key1=value2");
      expect(params.getAll("key1")).toEqual(["value1", "value2"]);
    });

    test("returns single-element array for single value", () => {
      const params = new URLSearchParams("topic=api");
      expect(params.getAll("topic")).toEqual(["api"]);
    });
  });

  describe("has", () => {
    test("returns true for existing key", () => {
      const params = new URLSearchParams("key1=value1&key2=value2");
      expect(params.has("key1")).toBe(true);
    });

    test("returns false for non-existing key", () => {
      const params = new URLSearchParams("key1=value1&key2=value2");
      expect(params.has("key3")).toBe(false);
    });
  });

  describe("set", () => {
    test("updates existing key", () => {
      const params = new URLSearchParams("key1=value1&key2=value2");
      params.set("key1", "newvalue");
      expect(params.get("key1")).toBe("newvalue");
    });

    test("overwrites multiple values with single value", () => {
      const params = new URLSearchParams("q=URLUtils.searchParams&topic=api");
      params.set("topic", "More webdev");
      expect(params.toString()).toBe("q=URLUtils.searchParams&topic=More+webdev");
    });
  });

  describe("sort", () => {
    test("sorts parameters by key name", () => {
      const params = new URLSearchParams("z=value1&y=value2&x=value3");
      params.sort();
      expect(params.toString()).toBe("x=value3&y=value2&z=value1");
    });
  });

  describe("iteration", () => {
    test("for...of iterates entries", () => {
      const params = new URLSearchParams("key1=value1&key2=value2");
      const entries = [];
      for (const entry of params) {
        entries.push(entry);
      }
      expect(entries).toEqual([
        ["key1", "value1"],
        ["key2", "value2"],
      ]);
    });

    // Skipped: URLSearchParams.forEach not yet implemented
    // test("forEach calls callback for each entry", () => {
    //   const params = new URLSearchParams("key1=value1&key2=value2");
    //   const results = [];
    //   params.forEach((value, key) => {
    //     results.push([key, value]);
    //   });
    //   expect(results).toEqual([
    //     ["key1", "value1"],
    //     ["key2", "value2"],
    //   ]);
    // });

    test("keys iterator", () => {
      const params = new URLSearchParams("key1=value1&key2=value2");
      const keys = [];
      for (const key of params.keys()) {
        keys.push(key);
      }
      expect(keys).toEqual(["key1", "key2"]);
    });

    test("values iterator", () => {
      const params = new URLSearchParams("key1=value1&key2=value2");
      const values = [];
      for (const value of params.values()) {
        values.push(value);
      }
      expect(values).toEqual(["value1", "value2"]);
    });

    test("entries iterator", () => {
      const params = new URLSearchParams("key1=value1&key2=value2");
      const entries = [];
      for (const entry of params.entries()) {
        entries.push(entry);
      }
      expect(entries).toEqual([
        ["key1", "value1"],
        ["key2", "value2"],
      ]);
    });
  });

  describe("integration with URL", () => {
    test("URL.searchParams returns URLSearchParams", () => {
      const url = new URL("http://example.com/search?query=%40");
      const params = new URLSearchParams(url.search);
      expect(params.has("query")).toBe(true);
    });

    test("searchParams from URL can be merged with object entries", () => {
      const url = new URL("https://example.com/?a=hello&b=world");
      const add_params = { c: "a", d: new String(2), e: false.toString() };
      const new_params = new URLSearchParams([
        ...Array.from(url.searchParams.entries()),
        ...Object.entries(add_params),
      ]).toString();
      expect(new_params).toBe("a=hello&b=world&c=a&d=2&e=false");
    });

    test("parsed searchParams from URL", () => {
      const url = new URL("https://example.com/?name=Jonathan%20Smith&age=18");
      expect(url.searchParams.get("name")).toBe("Jonathan Smith");
      expect(parseInt(url.searchParams.get("age"))).toBe(18);
    });

    test("searchParams append reflects in URL.search", () => {
      const url = new URL("https://example.com?key1=value1&key2=value2");
      url.searchParams.append("key3", "value3");
      expect(url.search).toBe("?key1=value1&key2=value2&key3=value3");
    });

    test("searchParams delete reflects in URL.search", () => {
      const url = new URL("https://example.com?key1=value1&key2=value2");
      url.searchParams.delete("key1");
      expect(url.search).toBe("?key2=value2");
    });
  });
});

describe("URL", () => {
  describe("constructor", () => {
    test("absolute URL", () => {
      const url = new URL("https://example.com:8080/path?query=123#fragment");
      expect(url.href).toBe("https://example.com:8080/path?query=123#fragment");
    });

    test("relative URL with base", () => {
      const url = new URL("/path", "https://example.com");
      expect(url.href).toBe("https://example.com/path");
    });

    test("relative path navigation with base", () => {
      const url = new URL("../cats", "http://www.example.com/dogs");
      expect(url.hostname).toBe("www.example.com");
      expect(url.pathname).toBe("/cats");
    });
  });

  describe("toString and toJSON", () => {
    test("toString returns href", () => {
      const url = new URL(
        "https://developer.mozilla.org/en-US/docs/Web/API/URL/toString",
      );
      expect(url.toString()).toBe(
        "https://developer.mozilla.org/en-US/docs/Web/API/URL/toString",
      );
    });

    test("toJSON returns href", () => {
      const url = new URL(
        "https://developer.mozilla.org/en-US/docs/Web/API/URL/toJSON",
      );
      expect(url.toJSON()).toBe(
        "https://developer.mozilla.org/en-US/docs/Web/API/URL/toJSON",
      );
    });
  });

  describe("properties", () => {
    test("hash", () => {
      const url = new URL(
        "https://developer.mozilla.org/en-US/docs/Web/API/URL/href#examples",
      );
      expect(url.hash).toBe("#examples");
    });

    test("host without non-default port", () => {
      const url = new URL(
        "https://developer.mozilla.org/en-US/docs/Web/API/URL/host",
      );
      expect(url.host).toBe("developer.mozilla.org");
    });

    test("host excludes default port (443 for https)", () => {
      const url = new URL(
        "https://developer.mozilla.org:443/en-US/docs/Web/API/URL/host",
      );
      expect(url.host).toBe("developer.mozilla.org");
    });

    test("host includes non-default port", () => {
      const url = new URL(
        "https://developer.mozilla.org:4097/en-US/docs/Web/API/URL/host",
      );
      expect(url.host).toBe("developer.mozilla.org:4097");
    });

    test("hostname", () => {
      const url = new URL(
        "https://developer.mozilla.org/en-US/docs/Web/API/URL/hostname",
      );
      expect(url.hostname).toBe("developer.mozilla.org");
    });

    test("origin with blob URL", () => {
      const url = new URL("blob:https://mozilla.org:443/");
      expect(url.origin).toBe("https://mozilla.org");
    });

    test("origin with default port", () => {
      const url = new URL("http://localhost:80/");
      expect(url.origin).toBe("http://localhost");
    });

    test("origin with non-default port", () => {
      const url = new URL("https://mozilla.org:8080/");
      expect(url.origin).toBe("https://mozilla.org:8080");
    });

    test("password", () => {
      const url = new URL(
        "https://anonymous:flabada@developer.mozilla.org/en-US/docs/Web/API/URL/password",
      );
      expect(url.password).toBe("flabada");
    });

    test("pathname", () => {
      const url = new URL(
        "https://developer.mozilla.org/en-US/docs/Web/API/URL/pathname?q=value",
      );
      expect(url.pathname).toBe("/en-US/docs/Web/API/URL/pathname");
    });

    test("username", () => {
      const url = new URL(
        "https://anonymous:flabada@developer.mozilla.org/en-US/docs/Web/API/URL/username",
      );
      expect(url.username).toBe("anonymous");
    });

    test("search", () => {
      const url = new URL(
        "https://developer.mozilla.org/en-US/docs/Web/API/URL/search?q=123",
      );
      expect(url.search).toBe("?q=123");
    });
  });

  describe("port", () => {
    test("https with non-default port", () => {
      expect(new URL("https://example.com:5443/svn/Repos/").port).toBe("5443");
    });

    test("http with non-default port", () => {
      expect(new URL("http://example.com:8080/svn/Repos/").port).toBe("8080");
    });

    test("https with default port (443) returns empty", () => {
      expect(new URL("https://example.com:443/svn/Repos/").port).toBe("");
    });

    test("http with default port (80) returns empty", () => {
      expect(new URL("http://example.com:80/svn/Repos/").port).toBe("");
    });

    test("https without explicit port returns empty", () => {
      expect(new URL("https://example.com/svn/Repos/").port).toBe("");
    });

    test("ftp with non-default port", () => {
      expect(new URL("ftp://example.com:221/svn/Repos/").port).toBe("221");
    });

    test("ftp with default port (21) returns empty", () => {
      expect(new URL("ftp://example.com:21/svn/Repos/").port).toBe("");
    });
  });

  describe("protocol", () => {
    test("https protocol", () => {
      expect(new URL("https://example.com:5443/svn/Repos/").protocol).toBe(
        "https:",
      );
    });

    test("http protocol", () => {
      expect(new URL("http://example.com:8080/svn/Repos/").protocol).toBe(
        "http:",
      );
    });

    test("ftp protocol", () => {
      expect(new URL("ftp://example.com:221/svn/Repos/").protocol).toBe(
        "ftp:",
      );
    });
  });

  describe("property setters", () => {
    test("protocol setter", () => {
      const url = new URL("https://example.com");
      url.protocol = "http:";
      expect(url.protocol).toBe("http:");
      expect(url.href).toBe("http://example.com/");
    });

    test("username and password setters", () => {
      const url = new URL("https://username:password@example.com");
      url.username = "newuser";
      url.password = "newpass";
      expect(url.username).toBe("newuser");
      expect(url.password).toBe("newpass");
      expect(url.href).toBe("https://newuser:newpass@example.com/");
    });

    test("host setter updates hostname and port", () => {
      const url = new URL("https://example.com:8080");
      url.host = "newexample.com:9090";
      expect(url.host).toBe("newexample.com:9090");
      expect(url.hostname).toBe("newexample.com");
      expect(url.port).toBe("9090");
    });

    test("pathname setter", () => {
      const url = new URL("https://example.com/path");
      url.pathname = "/newpath";
      expect(url.pathname).toBe("/newpath");
      expect(url.href).toBe("https://example.com/newpath");
    });

    test("search setter", () => {
      const url = new URL("https://example.com?query=123");
      url.search = "?newquery=456";
      expect(url.search).toBe("?newquery=456");
      expect(url.href).toBe("https://example.com/?newquery=456");
    });

    test("hash setter", () => {
      const url = new URL("https://example.com#fragment");
      url.hash = "#newfragment";
      expect(url.hash).toBe("#newfragment");
      expect(url.href).toBe("https://example.com/#newfragment");
    });

    test("pathname with unicode encoding", () => {
      const url = new URL("../cats", "http://www.example.com/dogs");
      url.hash = "tabby";
      expect(url.href).toBe("http://www.example.com/cats#tabby");
      url.pathname = "démonstration.html";
      expect(url.href).toBe(
        "http://www.example.com/d%C3%A9monstration.html#tabby",
      );
    });
  });

  describe("origin", () => {
    test("origin with port", () => {
      const url = new URL("https://example.com:8080/path?query=123#fragment");
      expect(url.origin).toBe("https://example.com:8080");
    });
  });

  describe("URL.parse", () => {
    test("absolute URL", () => {
      const result = URL.parse("https://developer.mozilla.org/en-US/docs");
      expect(result.href).toBe("https://developer.mozilla.org/en-US/docs");
    });

    test("relative reference with base URL", () => {
      const result = URL.parse(
        "en-US/docs",
        "https://developer.mozilla.org",
      );
      expect(result.href).toBe("https://developer.mozilla.org/en-US/docs");
    });

    test("relative path with complex base URL", () => {
      const result = URL.parse(
        "/different/place",
        "https://developer.mozilla.org:443/some/path?id=4",
      );
      expect(result.href).toBe(
        "https://developer.mozilla.org/different/place",
      );
    });

    test("absolute URL ignores base", () => {
      const result = URL.parse(
        "https://example.org/some/docs",
        "https://developer.mozilla.org",
      );
      expect(result.href).toBe("https://example.org/some/docs");
    });

    test("invalid base URL returns null", () => {
      const result = URL.parse(
        "en-US/docs",
        "https//developer.mozilla.org",
      );
      expect(result).toBe(null);
    });

    test("with URL object as base", () => {
      const result = URL.parse(
        "/en-US/docs",
        new URL("https://developer.mozilla.org/"),
      );
      expect(result.href).toBe("https://developer.mozilla.org/en-US/docs");
    });
  });

  describe("URL.canParse", () => {
    test("valid absolute URL", () => {
      expect(URL.canParse("https://example.com/path")).toBe(true);
    });

    test("invalid URL", () => {
      expect(URL.canParse("invalid url")).toBe(false);
    });

    test("valid relative URL with base", () => {
      expect(
        URL.canParse("../cats", "http://www.example.com/dogs"),
      ).toBe(true);
    });

    test("invalid base URL", () => {
      expect(
        URL.canParse("en-US/docs", "https//developer.mozilla.org"),
      ).toBe(false);
    });

    test("absolute URL with base (base ignored)", () => {
      expect(
        URL.canParse(
          "https://example.org/some/docs",
          "https://developer.mozilla.org",
        ),
      ).toBe(true);
    });
  });
});
