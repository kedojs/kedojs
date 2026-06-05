import assert from "@kedo/assert";

/**
 * Expectation API
 */
class Expectation {
    constructor(private actual: any) {}

    toBe(expected: any): void {
        assert.strictEqual(this.actual, expected);
    }

    toEqual(expected: any): void {
        assert.deepStrictEqual(this.actual, expected);
    }

    toBeNull(): void {
        assert.strictEqual(this.actual, null);
    }

    toBeUndefined(): void {
        assert.strictEqual(this.actual, undefined);
    }

    toBeDefined(): void {
        assert.isDefined(this.actual);
    }

    toBeTruthy(): void {
        assert.ok(this.actual);
    }

    toBeFalsy(): void {
        assert.ok(!this.actual);
    }

    toBeInstanceOf(constructor: new (...args: any[]) => any): void {
        assert.isInstanceOf(this.actual, constructor);
    }

    toBeArray(): void {
        assert.isArray(this.actual);
    }

    toThrow(
        error?: string | RegExp | Error | (new (...args: any[]) => Error),
    ): void {
        if (typeof this.actual !== "function") {
            throw new Error("Expected value must be a function");
        }
        assert.throws(this.actual, error as any);
    }

    toMatch(pattern: RegExp): void {
        if (typeof this.actual !== "string") {
            throw new Error("Expected value must be a string");
        }
        assert.match(this.actual, pattern);
    }

    toContain(item: any): void {
        if (Array.isArray(this.actual)) {
            assert.ok(
                this.actual.includes(item),
                `Expected array to contain ${item}`,
            );
        } else if (typeof this.actual === "string") {
            assert.ok(
                this.actual.includes(item),
                `Expected string to contain ${item}`,
            );
        } else {
            throw new Error("Expected value must be an array or string");
        }
    }

    toHaveLength(length: number): void {
        if (!this.actual || typeof this.actual.length !== "number") {
            throw new Error("Expected value must have a length property");
        }
        assert.strictEqual(this.actual.length, length);
    }

    toBeCloseTo(expected: number, precision: number = 2): void {
        if (typeof this.actual !== "number" || typeof expected !== "number") {
            throw new Error("Expected values must be numbers");
        }
        const diff = Math.abs(this.actual - expected);
        const threshold = Math.pow(10, -precision) / 2;
        assert.ok(
            diff < threshold,
            `Expected ${this.actual} to be close to ${expected} within ${precision} decimal places`,
        );
    }

    toBeLessThan(expected: number): void {
        if (typeof this.actual !== "number" || typeof expected !== "number") {
            throw new Error("Expected values must be numbers");
        }
        assert.ok(
            this.actual < expected,
            `Expected ${this.actual} to be less than ${expected}`,
        );
    }

    toBeGreaterThan(expected: number): void {
        if (typeof this.actual !== "number" || typeof expected !== "number") {
            throw new Error("Expected values must be numbers");
        }
        assert.ok(
            this.actual > expected,
            `Expected ${this.actual} to be greater than ${expected}`,
        );
    }

    toBeLessThanOrEqual(expected: number): void {
        if (typeof this.actual !== "number" || typeof expected !== "number") {
            throw new Error("Expected values must be numbers");
        }
        assert.ok(
            this.actual <= expected,
            `Expected ${this.actual} to be less than or equal to ${expected}`,
        );
    }

    toBeGreaterThanOrEqual(expected: number): void {
        if (typeof this.actual !== "number" || typeof expected !== "number") {
            throw new Error("Expected values must be numbers");
        }
        assert.ok(
            this.actual >= expected,
            `Expected ${this.actual} to be greater than or equal to ${expected}`,
        );
    }

    // Mock function matchers
    toHaveBeenCalled(): void {
        if (this.actual && typeof this.actual.toHaveBeenCalled === "function") {
            this.actual.toHaveBeenCalled();
        } else {
            throw new Error("Expected value must be a mock function");
        }
    }

    toHaveBeenCalledTimes(times: number): void {
        if (
            this.actual &&
            typeof this.actual.toHaveBeenCalledTimes === "function"
        ) {
            this.actual.toHaveBeenCalledTimes(times);
        } else {
            throw new Error("Expected value must be a mock function");
        }
    }

    toHaveBeenCalledWith(...args: any[]): void {
        if (
            this.actual &&
            typeof this.actual.toHaveBeenCalledWith === "function"
        ) {
            this.actual.toHaveBeenCalledWith(...args);
        } else {
            throw new Error("Expected value must be a mock function");
        }
    }

    toHaveBeenLastCalledWith(...args: any[]): void {
        if (
            this.actual &&
            typeof this.actual.toHaveBeenLastCalledWith === "function"
        ) {
            this.actual.toHaveBeenLastCalledWith(...args);
        } else {
            throw new Error("Expected value must be a mock function");
        }
    }

    // Promise matchers
    get resolves(): AsyncExpectation {
        if (!this.actual || typeof this.actual.then !== "function") {
            throw new Error("Expected value must be a Promise");
        }
        return new AsyncExpectation(this.actual, false);
    }

    get rejects(): AsyncExpectation {
        if (!this.actual || typeof this.actual.then !== "function") {
            throw new Error("Expected value must be a Promise");
        }
        return new AsyncExpectation(this.actual, true);
    }

    // Negation
    get not(): NegatedExpectation {
        return new NegatedExpectation(this.actual);
    }
}

class AsyncExpectation {
    constructor(
        private promise: Promise<any>,
        private shouldReject: boolean,
    ) {}

    async toBe(expected: any): Promise<void> {
        if (this.shouldReject) {
            await assert.rejects(this.promise);
        } else {
            const actual = await this.promise;
            assert.strictEqual(actual, expected);
        }
    }

    async toEqual(expected: any): Promise<void> {
        if (this.shouldReject) {
            await assert.rejects(this.promise);
        } else {
            const actual = await this.promise;
            assert.deepStrictEqual(actual, expected);
        }
    }

    async toThrow(
        error?: string | RegExp | Error | (new (...args: any[]) => Error),
    ): Promise<void> {
        await assert.rejects(this.promise, error as any);
    }
}

class NegatedExpectation {
    constructor(private actual: any) {}

    toBe(expected: any): void {
        assert.notStrictEqual(this.actual, expected);
    }

    toEqual(expected: any): void {
        assert.notDeepStrictEqual(this.actual, expected);
    }

    toBeNull(): void {
        assert.notStrictEqual(this.actual, null);
    }

    toBeUndefined(): void {
        assert.notStrictEqual(this.actual, undefined);
    }

    toBeTruthy(): void {
        assert.ok(!this.actual);
    }

    toBeFalsy(): void {
        assert.ok(this.actual);
    }

    toBeArray(): void {
        assert.ok(
            !Array.isArray(this.actual),
            "Expected value not to be an array",
        );
    }

    toBeCloseTo(expected: number, precision: number = 2): void {
        if (typeof this.actual !== "number" || typeof expected !== "number") {
            throw new Error("Expected values must be numbers");
        }
        const diff = Math.abs(this.actual - expected);
        const threshold = Math.pow(10, -precision) / 2;
        assert.ok(
            diff >= threshold,
            `Expected ${this.actual} not to be close to ${expected} within ${precision} decimal places`,
        );
    }

    toBeLessThan(expected: number): void {
        if (typeof this.actual !== "number" || typeof expected !== "number") {
            throw new Error("Expected values must be numbers");
        }
        assert.ok(
            this.actual >= expected,
            `Expected ${this.actual} not to be less than ${expected}`,
        );
    }

    toBeGreaterThan(expected: number): void {
        if (typeof this.actual !== "number" || typeof expected !== "number") {
            throw new Error("Expected values must be numbers");
        }
        assert.ok(
            this.actual <= expected,
            `Expected ${this.actual} not to be greater than ${expected}`,
        );
    }

    toThrow(): void {
        if (typeof this.actual !== "function") {
            throw new Error("Expected value must be a function");
        }
        assert.doesNotThrow(this.actual);
    }

    toMatch(pattern: RegExp): void {
        if (typeof this.actual !== "string") {
            throw new Error("Expected value must be a string");
        }
        assert.doesNotMatch(this.actual, pattern);
    }

    toContain(item: any): void {
        if (Array.isArray(this.actual)) {
            assert.ok(
                !this.actual.includes(item),
                `Expected array not to contain ${item}`,
            );
        } else if (typeof this.actual === "string") {
            assert.ok(
                !this.actual.includes(item),
                `Expected string not to contain ${item}`,
            );
        } else {
            throw new Error("Expected value must be an array or string");
        }
    }

    toHaveBeenCalled(): void {
        if (this.actual && typeof this.actual.mock === "object") {
            assert.ok(
                this.actual.mock.calls.length === 0,
                "Expected mock function not to have been called",
            );
        } else {
            throw new Error("Expected value must be a mock function");
        }
    }
}

export function expect(actual: any): Expectation {
    return new Expectation(actual);
}
