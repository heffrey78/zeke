module.exports = {
    root: true,
    parser: '@typescript-eslint/parser',
    parserOptions: {
        ecmaVersion: 2020,
        sourceType: 'module'
    },
    plugins: [
        '@typescript-eslint',
    ],
    extends: [
        'eslint:recommended'
    ],
    env: {
        node: true,
        es6: true
    },
    rules: {
        // Critical security and reliability rules
        'no-debugger': 'error',
        'no-alert': 'error',
        'no-eval': 'error',
        'no-implied-eval': 'error',
        'no-new-func': 'error',
        'no-script-url': 'error',
        'no-with': 'error',
        
        // Best practices for production
        'curly': ['error', 'all'],
        'eqeqeq': ['error', 'always'],
        'no-fallthrough': 'error',
        'no-empty': 'error',
        'no-unreachable': 'error',
        'prefer-const': 'error',
        'no-var': 'error',
        
        // TypeScript rules (warnings for maintainability)
        '@typescript-eslint/no-unused-vars': ['warn', { 'argsIgnorePattern': '^_' }],
        '@typescript-eslint/no-explicit-any': 'warn',
        
        // Allow console in development
        'no-console': 'off'
    },
    overrides: [
        {
            // Test files configuration
            files: ['src/test/**/*.ts'],
            env: {
                mocha: true
            },
            rules: {
                '@typescript-eslint/no-explicit-any': 'off',
                'no-unused-expressions': 'off'
            }
        }
    ]
};