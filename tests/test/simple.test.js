import { describe, test, expect, beforeEach, mock, runTests } from "@kedo/test";

// Simple test data
class SimpleCounter {
    constructor() {
        this.value = 0;
    }

    increment() {
        this.value++;
        return this.value;
    }

    decrement() {
        this.value--;
        return this.value;
    }

    getValue() {
        return this.value;
    }
}

// Basic functionality tests
describe("Simple Counter", () => {
    let counter;

    beforeEach(() => {
        counter = new SimpleCounter();
    });

    test("should start with zero", () => {
        expect(counter.getValue()).toBe(0);
    });

    test("should increment correctly", () => {
        expect(counter.increment()).toBe(1);
        expect(counter.getValue()).toBe(1);
    });

    test("should decrement correctly", () => {
        counter.increment();
        expect(counter.decrement()).toBe(0);
    });
});

// Test expectations
describe("Expectation matchers", () => {
    test("basic equality", () => {
        expect(1 + 1).toBe(2);
        expect("hello").toBe("hello");
    });

    test("deep equality", () => {
        expect({ a: 1, b: 2 }).toEqual({ a: 1, b: 2 });
        expect([1, 2, 3]).toEqual([1, 2, 3]);
    });

    test("truthiness", () => {
        expect(true).toBeTruthy();
        expect(false).toBeFalsy();
        expect(null).toBeNull();
        expect(undefined).toBeUndefined();
    });

    test("arrays and strings", () => {
        expect([1, 2, 3]).toContain(2);
        expect("hello world").toContain("world");
        expect([1, 2, 3]).toHaveLength(3);
    });
});

// Test mocking
describe("Mock functions", () => {
    test("basic mock functionality", () => {
        const mockFn = mock.fn();
        mockFn("test");

        expect(mockFn).toHaveBeenCalled();
        expect(mockFn).toHaveBeenCalledWith("test");
    });

    test("mock with return value", () => {
        const mockFn = mock.fn();
        mockFn.mockReturnValue(42);

        expect(mockFn()).toBe(42);
    });
});

// Test error handling
describe("Error handling", () => {
    test("should catch thrown errors", () => {
        expect(() => {
            throw new Error("Test error");
        }).toThrow("Test error");
    });
});

// Run the tests
runTests().then((summary) => {
    console.log("\n✨ Test library verification complete!");
    console.log(`Results: ${summary.passed}/${summary.total} tests passed`);

    if (summary.failed === 0) {
        console.log("🎉 Test library is working correctly!");
    } else {
        console.log("❌ Some tests failed - check implementation");
    }
});
