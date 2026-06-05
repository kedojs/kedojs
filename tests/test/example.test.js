import {
    describe,
    test,
    expect,
    beforeEach,
    afterEach,
    beforeAll,
    afterAll,
    mock,
    todo,
    runTests,
} from "@kedo/test";

// Example class to test
class Calculator {
    constructor() {
        this.history = [];
    }

    add(a, b) {
        const result = a + b;
        this.history.push({ operation: "add", operands: [a, b], result });
        return result;
    }

    subtract(a, b) {
        const result = a - b;
        this.history.push({ operation: "subtract", operands: [a, b], result });
        return result;
    }

    multiply(a, b) {
        const result = a * b;
        this.history.push({ operation: "multiply", operands: [a, b], result });
        return result;
    }

    divide(a, b) {
        if (b === 0) {
            throw new Error("Division by zero");
        }
        const result = a / b;
        this.history.push({ operation: "divide", operands: [a, b], result });
        return result;
    }

    clear() {
        this.history = [];
    }

    getHistory() {
        return [...this.history];
    }

    async asyncAdd(a, b) {
        return new Promise((resolve) => {
            setTimeout(() => {
                resolve(this.add(a, b));
            }, 10);
        });
    }
}

// Example async utility
async function fetchUserData(id) {
    if (id < 0) {
        throw new Error("Invalid user ID");
    }
    return new Promise((resolve) => {
        setTimeout(() => {
            resolve({ id, name: `User${id}`, email: `user${id}@example.com` });
        }, 5);
    });
}

// Test suite demonstrating basic functionality
describe("Calculator", () => {
    let calculator;

    beforeEach(() => {
        calculator = new Calculator();
    });

    afterEach(() => {
        calculator.clear();
    });

    describe("Basic arithmetic operations", () => {
        test("should add two numbers correctly", () => {
            expect(calculator.add(2, 3)).toBe(5);
            expect(calculator.add(-1, 1)).toBe(0);
            expect(calculator.add(0.1, 0.2)).toBeCloseTo(0.3);
        });

        test("should subtract two numbers correctly", () => {
            expect(calculator.subtract(5, 3)).toBe(2);
            expect(calculator.subtract(1, 1)).toBe(0);
            expect(calculator.subtract(-1, -1)).toBe(0);
        });

        test("should multiply two numbers correctly", () => {
            expect(calculator.multiply(3, 4)).toBe(12);
            expect(calculator.multiply(-2, 3)).toBe(-6);
            expect(calculator.multiply(0, 100)).toBe(0);
        });

        test("should divide two numbers correctly", () => {
            expect(calculator.divide(10, 2)).toBe(5);
            expect(calculator.divide(7, 2)).toBe(3.5);
            expect(calculator.divide(-8, 2)).toBe(-4);
        });

        test("should throw error when dividing by zero", () => {
            expect(() => calculator.divide(5, 0)).toThrow("Division by zero");
            expect(() => calculator.divide(5, 0)).toThrow(Error);
        });
    });

    describe("History tracking", () => {
        test("should track operation history", () => {
            calculator.add(1, 2);
            calculator.multiply(3, 4);

            const history = calculator.getHistory();
            expect(history).toHaveLength(2);
            expect(history[0]).toEqual({
                operation: "add",
                operands: [1, 2],
                result: 3,
            });
            expect(history[1]).toEqual({
                operation: "multiply",
                operands: [3, 4],
                result: 12,
            });
        });

        test("should clear history", () => {
            calculator.add(1, 2);
            expect(calculator.getHistory()).toHaveLength(1);

            calculator.clear();
            expect(calculator.getHistory()).toHaveLength(0);
        });
    });

    describe("Async operations", () => {
        test("should handle async addition", async () => {
            const result = await calculator.asyncAdd(5, 7);
            expect(result).toBe(12.5);
        });

        test("should track async operations in history", async () => {
            await calculator.asyncAdd(3, 4);
            const history = calculator.getHistory();
            expect(history).toHaveLength(1);
            expect(history[0].result).toBe(7);
        });
    });
});

// Test suite demonstrating expectation matchers
describe("Expectation matchers", () => {
    describe("Equality matchers", () => {
        test("toBe for strict equality", () => {
            expect(1).toBe(1);
            expect("hello").toBe("hello");
            expect(true).toBe(true);
            expect(null).toBe(null);
        });

        test("toEqual for deep equality", () => {
            expect({ a: 1, b: 2 }).toEqual({ a: 1, b: 2 });
            expect([1, 2, 3]).toEqual([1, 2, 3]);
            expect({ nested: { value: 42 } }).toEqual({
                nested: { value: 42 },
            });
        });

        test("not matcher for negation", () => {
            expect(1).not.toBe(2);
            expect("hello").not.toBe("world");
            expect({ a: 1 }).not.toEqual({ a: 2 });
        });
    });

    describe("Nullish matchers", () => {
        test("toBeNull", () => {
            expect(null).toBeNull();
            expect(undefined).not.toBeNull();
        });

        test("toBeUndefined", () => {
            expect(undefined).toBeUndefined();
            expect(null).not.toBeUndefined();
        });

        test("toBeDefined", () => {
            expect(42).toBeDefined();
            expect("").toBeDefined();
            expect(0).toBeDefined();
            expect(false).toBeDefined();
        });
    });

    describe("Truthiness matchers", () => {
        test("toBeTruthy", () => {
            expect(true).toBeTruthy();
            expect(1).toBeTruthy();
            expect("hello").toBeTruthy();
            expect([]).toBeTruthy();
            expect({}).toBeTruthy();
        });

        test("toBeFalsy", () => {
            expect(false).toBeFalsy();
            expect(0).toBeFalsy();
            expect("").toBeFalsy();
            expect(null).toBeFalsy();
            expect(undefined).toBeFalsy();
        });
    });

    describe("Type matchers", () => {
        test("toBeInstanceOf", () => {
            expect(new Date()).toBeInstanceOf(Date);
            expect([]).toBeInstanceOf(Array);
            expect(new Error()).toBeInstanceOf(Error);
            expect(new Calculator()).toBeInstanceOf(Calculator);
        });

        test("toBeArray", () => {
            expect([]).toBeArray();
            expect([1, 2, 3]).toBeArray();
            expect("not array").not.toBeArray();
        });
    });

    describe("String matchers", () => {
        test("toMatch with regex", () => {
            expect("hello world").toMatch(/world/);
            expect("user@example.com").toMatch(/^[\w.]+@[\w.]+$/);
            expect("123-456-7890").toMatch(/^\d{3}-\d{3}-\d{4}$/);
        });

        test("toContain for strings", () => {
            expect("hello world").toContain("world");
            expect("JavaScript").toContain("Script");
        });
    });

    describe("Array matchers", () => {
        test("toContain for arrays", () => {
            expect([1, 2, 3]).toContain(2);
            expect(["a", "b", "c"]).toContain("b");
        });

        test("toHaveLength", () => {
            expect([1, 2, 3]).toHaveLength(3);
            expect("hello").toHaveLength(5);
            expect([]).toHaveLength(0);
        });
    });
});

// Test suite demonstrating async testing
describe("Async testing", () => {
    test("async function with await", async () => {
        const user = await fetchUserData(1);
        expect(user).toBeDefined();
        expect(user.id).toBe(1);
        expect(user.name).toBe("User1");
    });

    test("promise resolves", async () => {
        await expect(fetchUserData(2)).resolves.toEqual({
            id: 2,
            name: "User2",
            email: "user2@example.com",
        });
    });

    test("promise rejects", async () => {
        await expect(fetchUserData(-1)).rejects.toThrow("Invalid user ID");
    });

    test("promise rejects with specific error", async () => {
        await expect(fetchUserData(-5)).rejects.toThrow(Error);
    });
});

// Test suite demonstrating mocking
describe("Mocking", () => {
    test("basic mock function", () => {
        const mockFn = mock.fn();

        mockFn("arg1", "arg2");
        mockFn("arg3");

        expect(mockFn).toHaveBeenCalled();
        expect(mockFn).toHaveBeenCalledTimes(2);
        expect(mockFn).toHaveBeenCalledWith("arg1", "arg2");
        expect(mockFn).toHaveBeenCalledWith("arg3");
    });

    test("mock with return value", () => {
        const mockFn = mock.fn();
        mockFn.mockReturnValue(42);

        expect(mockFn()).toBe(42);
        expect(mockFn("any", "args")).toBe(42);
    });

    test("mock with implementation", () => {
        const mockFn = mock.fn();
        mockFn.mockImplementation((x) => x * 2);

        expect(mockFn(5)).toBe(10);
        expect(mockFn(3)).toBe(6);
    });

    test("mock implementation once", () => {
        const mockFn = mock.fn();
        mockFn.mockImplementationOnce((x) => x * 3);
        mockFn.mockImplementation((x) => x * 2);

        expect(mockFn(5)).toBe(15); // First call uses the "once" implementation
        expect(mockFn(5)).toBe(10); // Subsequent calls use regular implementation
        expect(mockFn(3)).toBe(6);
    });

    test("mock call data", () => {
        const mockFn = mock.fn();

        mockFn("first", "call");
        mockFn("second");

        expect(mockFn.mock.calls).toEqual([["first", "call"], ["second"]]);
    });

    test("clearing and resetting mocks", () => {
        const mockFn = mock.fn();
        mockFn.mockImplementation(() => "test");

        mockFn("call1");
        expect(mockFn).toHaveBeenCalledTimes(1);

        mockFn.mockClear();
        expect(mockFn).toHaveBeenCalledTimes(0);
        expect(mockFn()).toBe("test"); // Implementation still works

        mockFn.mockReset();
        expect(mockFn()).toBeUndefined(); // Implementation is reset
    });
});

// Test suite demonstrating lifecycle hooks
describe("Lifecycle hooks", () => {
    let setupOrder = [];

    beforeAll(() => {
        setupOrder.push("beforeAll");
    });

    afterAll(() => {
        setupOrder.push("afterAll");
        console.log("Setup order:", setupOrder);
    });

    beforeEach(() => {
        setupOrder.push("beforeEach");
    });

    afterEach(() => {
        setupOrder.push("afterEach");
    });

    test("first test", () => {
        setupOrder.push("test1");
        expect(setupOrder).toContain("beforeAll");
        expect(setupOrder).toContain("beforeEach");
    });

    test("second test", () => {
        setupOrder.push("test2");
        expect(setupOrder).toContain("beforeEach");
        expect(setupOrder).toContain("afterEach");
    });
});

// Demonstrate test control features
describe("Test control features", () => {
    test("normal test that runs", () => {
        expect(true).toBe(true);
    });

    test.skip("skipped test", () => {
        expect(false).toBe(true); // This won't run
    });

    // Uncomment to test 'only' functionality
    // only.test("focused test", () => {
    //     expect(true).toBe(true);
    // });

    todo("implement user deletion feature");
    todo("add email validation");
});

// Test complex scenarios
describe("Complex scenarios", () => {
    let apiClient;
    let mockFetch;

    beforeEach(() => {
        mockFetch = mock.fn();
        apiClient = {
            fetch: mockFetch,
            async getUser(id) {
                const response = await this.fetch(`/users/${id}`);
                return response.json();
            },
        };
    });

    test("API client integration", async () => {
        const mockUser = { id: 1, name: "John" };
        mockFetch.mockResolvedValue({
            json: mock.fn().mockResolvedValue(mockUser),
        });

        const user = await apiClient.getUser(1);

        expect(mockFetch).toHaveBeenCalledWith("/users/1");
        expect(user).toEqual(mockUser);
    });

    test("error handling in API client", async () => {
        mockFetch.mockRejectedValue(new Error("Network error"));

        await expect(apiClient.getUser(1)).rejects.toThrow("Network error");
        expect(mockFetch).toHaveBeenCalledWith("/users/1");
    });
});

// Edge cases and error conditions
describe("Edge cases", () => {
    test("handling large numbers", () => {
        const calc = new Calculator();
        expect(calc.add(Number.MAX_SAFE_INTEGER, 1)).toBe(
            Number.MAX_SAFE_INTEGER + 1,
        );
    });

    test("handling floating point precision", () => {
        const calc = new Calculator();
        const result = calc.add(0.1, 0.2);
        expect(Math.abs(result - 0.3)).toBeLessThan(0.000001);
    });

    test("handling special values", () => {
        const calc = new Calculator();
        expect(calc.multiply(Infinity, 2)).toBe(Infinity);
        expect(isNaN(calc.multiply(NaN, 2))).toBe(true);
    });
});

// Run all tests
runTests().then((summary) => {
    console.log("\n🎯 Test execution completed!");

    if (summary.failed > 0) {
        console.log("❌ Some tests failed. Check the results above.");
    } else {
        console.log("🎉 All tests passed successfully!");
    }

    console.log(`\n📈 Final Summary:`);
    console.log(`   • Total tests: ${summary.total}`);
    console.log(`   • Passed: ${summary.passed}`);
    console.log(`   • Failed: ${summary.failed}`);
    console.log(`   • Skipped: ${summary.skipped}`);
    console.log(`   • Todo: ${summary.todo}`);
    console.log(`   • Duration: ${summary.duration}ms`);
});
