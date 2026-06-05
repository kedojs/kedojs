# @kedo/test

A comprehensive testing framework for KedoJS inspired by Jest and Node.js test runner. This library provides a complete testing solution with assertions, test organization, lifecycle hooks, mocking capabilities, and detailed reporting.

## Features

- **Test Organization**: Group tests with `describe()` blocks and individual tests with `test()` or `it()`
- **Lifecycle Hooks**: Setup and teardown with `beforeAll()`, `afterAll()`, `beforeEach()`, `afterEach()`
- **Rich Assertions**: Comprehensive expectation API with matchers for all common scenarios
- **Async Support**: Full support for async tests and promise-based assertions
- **Test Control**: Skip tests with `skip`, focus on specific tests with `only`, mark incomplete tests with `todo`
- **Mocking**: Function mocking with call tracking and implementation control
- **Detailed Reporting**: Clear test results with duration, status, and error information
- **TypeScript Support**: Complete type definitions for excellent developer experience

## Installation

```javascript
import { describe, test, expect, beforeEach } from "@kedo/test";
// or
import test from "@kedo/test";
```

## Quick Start

```javascript
import { describe, test, expect, beforeEach, afterEach } from "@kedo/test";

describe("Calculator", () => {
  let calculator;

  beforeEach(() => {
    calculator = new Calculator();
  });

  test("should add two numbers", () => {
    expect(calculator.add(2, 3)).toBe(5);
  });

  test("should handle async operations", async () => {
    const result = await calculator.asyncMultiply(4, 5);
    expect(result).toBe(20);
  });
});
```

## API Reference

### Test Definition

#### `describe(name, fn)`
Groups related tests together.

```javascript
describe("User Authentication", () => {
  test("should validate correct credentials", () => {
    // test implementation
  });
  
  test("should reject invalid credentials", () => {
    // test implementation
  });
});
```

#### `test(name, fn)` / `it(name, fn)`
Defines an individual test. `it` is an alias for `test`.

```javascript
test("should return user data", () => {
  const user = getUser(123);
  expect(user.name).toBe("John Doe");
});

// Async tests
test("should fetch user data", async () => {
  const user = await fetchUser(123);
  expect(user).toBeDefined();
});
```

### Lifecycle Hooks

#### `beforeAll(fn)`
Runs once before all tests in the current scope.

```javascript
describe("Database tests", () => {
  beforeAll(async () => {
    await connectToDatabase();
  });
  
  // tests...
});
```

#### `afterAll(fn)`
Runs once after all tests in the current scope.

```javascript
describe("Database tests", () => {
  afterAll(async () => {
    await closeDatabase();
  });
  
  // tests...
});
```

#### `beforeEach(fn)`
Runs before each test in the current scope.

```javascript
describe("Counter tests", () => {
  let counter;
  
  beforeEach(() => {
    counter = new Counter();
  });
  
  // tests...
});
```

#### `afterEach(fn)`
Runs after each test in the current scope.

```javascript
describe("File tests", () => {
  afterEach(() => {
    cleanupTempFiles();
  });
  
  // tests...
});
```

### Expectations

#### `expect(value)`
Creates an expectation for the given value.

```javascript
expect(actual).toBe(expected);
```

### Basic Matchers

#### `.toBe(expected)`
Strict equality (===).

```javascript
expect(2 + 2).toBe(4);
expect(object).toBe(object);
```

#### `.toEqual(expected)`
Deep equality for objects and arrays.

```javascript
expect({ a: 1, b: 2 }).toEqual({ a: 1, b: 2 });
expect([1, 2, 3]).toEqual([1, 2, 3]);
```

#### `.toBeNull()`
Checks if value is null.

```javascript
expect(null).toBeNull();
```

#### `.toBeUndefined()`
Checks if value is undefined.

```javascript
expect(undefined).toBeUndefined();
```

#### `.toBeDefined()`
Checks if value is not null or undefined.

```javascript
expect("hello").toBeDefined();
```

#### `.toBeTruthy()`
Checks if value is truthy.

```javascript
expect(true).toBeTruthy();
expect("hello").toBeTruthy();
expect(1).toBeTruthy();
```

#### `.toBeFalsy()`
Checks if value is falsy.

```javascript
expect(false).toBeFalsy();
expect("").toBeFalsy();
expect(0).toBeFalsy();
```

### Type Matchers

#### `.toBeInstanceOf(constructor)`
Checks if value is an instance of a constructor.

```javascript
expect(new Date()).toBeInstanceOf(Date);
expect([]).toBeInstanceOf(Array);
```

#### `.toBeArray()`
Checks if value is an array.

```javascript
expect([1, 2, 3]).toBeArray();
```

### Function Matchers

#### `.toThrow(error?)`
Checks if function throws an error.

```javascript
expect(() => {
  throw new Error("Something went wrong");
}).toThrow();

expect(() => {
  throw new TypeError("Invalid type");
}).toThrow(TypeError);

expect(() => {
  throw new Error("Not found");
}).toThrow(/not found/i);
```

### String Matchers

#### `.toMatch(pattern)`
Checks if string matches a regular expression.

```javascript
expect("hello world").toMatch(/world/);
expect("user@example.com").toMatch(/^[\w.]+@[\w.]+$/);
```

### Array/String Matchers

#### `.toContain(item)`
Checks if array contains item or string contains substring.

```javascript
expect([1, 2, 3]).toContain(2);
expect("hello world").toContain("world");
```

#### `.toHaveLength(length)`
Checks the length of arrays, strings, or objects with length property.

```javascript
expect([1, 2, 3]).toHaveLength(3);
expect("hello").toHaveLength(5);
```

### Promise Matchers

#### `.resolves`
For testing promise resolution.

```javascript
await expect(Promise.resolve("success")).resolves.toBe("success");
await expect(fetchUser(123)).resolves.toEqual({ id: 123, name: "John" });
```

#### `.rejects`
For testing promise rejection.

```javascript
await expect(Promise.reject(new Error("failed"))).rejects.toThrow("failed");
await expect(invalidApiCall()).rejects.toThrow(ApiError);
```

### Negation

#### `.not`
Inverts any matcher.

```javascript
expect(1).not.toBe(2);
expect([1, 2]).not.toContain(3);
expect(() => validFunction()).not.toThrow();
```

## Test Control

### Skipping Tests

#### `skip.test()` / `skip.it()`
Skips individual tests.

```javascript
skip.test("not ready yet", () => {
  // This test will be skipped
});
```

### Focusing Tests

#### `only.test()` / `only.it()`
Runs only the specified tests.

```javascript
only.test("focus on this test", () => {
  // Only this test will run
});

test("this will be skipped", () => {
  // This won't run when 'only' is used
});
```

### Todo Tests

#### `todo(name)`
Marks a test as todo (not implemented yet).

```javascript
todo("implement user deletion");
```

## Mocking

### Mock Functions

#### `mock.fn(implementation?)`
Creates a mock function.

```javascript
const mockFn = mock.fn();
const mockWithImpl = mock.fn((x) => x * 2);

// Call the mock
mockFn("arg1", "arg2");

// Check calls
expect(mockFn).toHaveBeenCalled();
expect(mockFn).toHaveBeenCalledTimes(1);
expect(mockFn).toHaveBeenCalledWith("arg1", "arg2");
```

#### Mock Function Methods

```javascript
const mockFn = mock.fn();

// Set return value
mockFn.mockReturnValue(42);

// Set implementation
mockFn.mockImplementation((x) => x + 1);

// Set one-time implementation
mockFn.mockImplementationOnce((x) => x * 2);

// Clear call history
mockFn.mockClear();

// Reset everything
mockFn.mockReset();

// Access call data
console.log(mockFn.mock.calls);
console.log(mockFn.mock.results);
```

## Running Tests

### Manual Test Running

```javascript
import { runTests } from "@kedo/test";

// Define your tests...
describe("My tests", () => {
  test("example", () => {
    expect(true).toBe(true);
  });
});

// Run all tests
const summary = await runTests();
console.log(`Passed: ${summary.passed}/${summary.total}`);
```

### Test Results

The test runner provides detailed results:

```javascript
interface TestSummary {
  total: number;        // Total number of tests
  passed: number;       // Number of passed tests
  failed: number;       // Number of failed tests
  skipped: number;      // Number of skipped tests
  todo: number;         // Number of todo tests
  duration: number;     // Total duration in ms
  results: TestResult[]; // Detailed results for each test
}
```

## Advanced Examples

### Testing Async Code

```javascript
describe("Async operations", () => {
  test("async function with await", async () => {
    const data = await fetchData();
    expect(data).toBeDefined();
  });

  test("promise resolves", async () => {
    await expect(fetchUser(1)).resolves.toEqual({ id: 1, name: "John" });
  });

  test("promise rejects", async () => {
    await expect(fetchUser(-1)).rejects.toThrow("Invalid ID");
  });
});
```

### Testing with Mocks

```javascript
describe("API client", () => {
  test("should call fetch with correct parameters", () => {
    const mockFetch = mock.fn().mockReturnValue(
      Promise.resolve({ json: () => ({ success: true }) })
    );
    
    const client = new ApiClient(mockFetch);
    client.getUser(123);
    
    expect(mockFetch).toHaveBeenCalledWith("/users/123");
  });
});
```

### Complex Test Setup

```javascript
describe("User service", () => {
  let userService;
  let database;

  beforeAll(async () => {
    database = await setupTestDatabase();
  });

  afterAll(async () => {
    await cleanupTestDatabase(database);
  });

  beforeEach(() => {
    userService = new UserService(database);
  });

  afterEach(async () => {
    await database.clear();
  });

  describe("user creation", () => {
    test("should create user with valid data", async () => {
      const userData = { name: "John", email: "john@example.com" };
      const user = await userService.createUser(userData);
      
      expect(user).toEqual(expect.objectContaining(userData));
      expect(user.id).toBeDefined();
    });

    test("should reject invalid email", async () => {
      const userData = { name: "John", email: "invalid-email" };
      
      await expect(userService.createUser(userData))
        .rejects.toThrow("Invalid email format");
    });
  });
});
```

## Best Practices

1. **Descriptive Test Names**: Use clear, descriptive names that explain what the test does
2. **One Assertion Per Test**: Keep tests focused with single responsibility
3. **Setup and Teardown**: Use lifecycle hooks for consistent test environments
4. **Async Testing**: Always await async operations and use appropriate matchers
5. **Mock External Dependencies**: Isolate units under test from external systems
6. **Group Related Tests**: Use `describe` blocks to organize related functionality
7. **Test Edge Cases**: Include tests for error conditions and boundary values

## Integration with KedoJS

The test library integrates seamlessly with the KedoJS assert library and provides a complete testing solution for KedoJS applications. All assertion functions from `@kedo/assert` are available through the `expect()` API with additional test-specific functionality.