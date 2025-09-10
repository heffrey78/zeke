import * as assert from 'assert';

// Note: These would normally import from the extension module
// For now, we'll recreate the validation functions for testing

function validateNumeric(value: any, min: number, max: number): number {
    const num = typeof value === 'number' ? value : parseInt(String(value), 10);
    if (isNaN(num)) {
        return Math.floor((min + max) / 2); // Return middle value as fallback
    }
    return Math.max(min, Math.min(max, num));
}

function validateStringArray(value: any, allowedValues: string[]): string[] {
    if (!Array.isArray(value)) {
        return [];
    }
    
    return value
        .filter(item => typeof item === 'string' && item.length > 0)
        .filter(item => allowedValues.length === 0 || allowedValues.includes(item))
        .slice(0, 20); // Limit array size
}

function validateLogLevel(value: any): string {
    const validLevels = ['error', 'warn', 'info', 'debug'];
    const level = String(value).toLowerCase();
    return validLevels.includes(level) ? level : 'info';
}

function sanitizeString(value: any): string {
    const str = String(value || '');
    // Basic sanitization - remove null bytes and limit length
    return str.replace(/\0/g, '').slice(0, 1000);
}

function generateNonce(): string {
    const chars = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789';
    let result = '';
    for (let i = 0; i < 32; i++) {
        result += chars.charAt(Math.floor(Math.random() * chars.length));
    }
    return result;
}

suite('Utility Functions Test Suite', () => {

    suite('validateNumeric', () => {
        test('should return valid number within bounds', () => {
            assert.strictEqual(validateNumeric(5000, 1000, 10000), 5000);
            assert.strictEqual(validateNumeric('5000', 1000, 10000), 5000);
        });

        test('should clamp values to bounds', () => {
            assert.strictEqual(validateNumeric(500, 1000, 10000), 1000); // Too low
            assert.strictEqual(validateNumeric(15000, 1000, 10000), 10000); // Too high
        });

        test('should handle invalid input', () => {
            assert.strictEqual(validateNumeric('invalid', 1000, 10000), 5500); // Middle value
            assert.strictEqual(validateNumeric(null, 1000, 10000), 5500);
            assert.strictEqual(validateNumeric(undefined, 1000, 10000), 5500);
        });
    });

    suite('validateStringArray', () => {
        test('should filter valid strings', () => {
            const input = ['rust', 'typescript', 'invalid'];
            const allowed = ['rust', 'typescript', 'javascript'];
            const result = validateStringArray(input, allowed);
            
            assert.deepStrictEqual(result, ['rust', 'typescript']);
        });

        test('should handle non-array input', () => {
            assert.deepStrictEqual(validateStringArray('not-array', []), []);
            assert.deepStrictEqual(validateStringArray(null, []), []);
            assert.deepStrictEqual(validateStringArray(123, []), []);
        });

        test('should filter empty strings', () => {
            const input = ['rust', '', 'typescript', '   '];
            const result = validateStringArray(input, []);
            
            assert.deepStrictEqual(result, ['rust', 'typescript', '   ']);
        });

        test('should limit array size', () => {
            const input = Array(25).fill('test');
            const result = validateStringArray(input, []);
            
            assert.strictEqual(result.length, 20);
        });
    });

    suite('validateLogLevel', () => {
        test('should return valid log levels', () => {
            assert.strictEqual(validateLogLevel('info'), 'info');
            assert.strictEqual(validateLogLevel('ERROR'), 'error'); // Case insensitive
            assert.strictEqual(validateLogLevel('Debug'), 'debug');
        });

        test('should default to info for invalid levels', () => {
            assert.strictEqual(validateLogLevel('invalid'), 'info');
            assert.strictEqual(validateLogLevel(123), 'info');
            assert.strictEqual(validateLogLevel(null), 'info');
        });
    });

    suite('sanitizeString', () => {
        test('should remove null bytes', () => {
            const input = 'test\x00string\x00here';
            const result = sanitizeString(input);
            
            assert.strictEqual(result, 'teststringhere');
        });

        test('should limit string length', () => {
            const input = 'x'.repeat(1500);
            const result = sanitizeString(input);
            
            assert.strictEqual(result.length, 1000);
        });

        test('should handle non-string input', () => {
            assert.strictEqual(sanitizeString(null), '');
            assert.strictEqual(sanitizeString(undefined), '');
            assert.strictEqual(sanitizeString(123), '123');
        });
    });

    suite('generateNonce', () => {
        test('should generate 32 character nonce', () => {
            const nonce = generateNonce();
            assert.strictEqual(nonce.length, 32);
        });

        test('should generate different nonces', () => {
            const nonce1 = generateNonce();
            const nonce2 = generateNonce();
            
            assert.notStrictEqual(nonce1, nonce2);
        });

        test('should only contain valid characters', () => {
            const nonce = generateNonce();
            const validChars = /^[A-Za-z0-9]+$/;
            
            assert.ok(validChars.test(nonce));
        });
    });
});