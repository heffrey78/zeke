#!/bin/bash
# Comprehensive test script for Zeke system

set -euo pipefail

# Colors for output
RED='\033[0;31m'
GREEN='\033[0;32m'
YELLOW='\033[1;33m'
NC='\033[0m' # No Color

# Script directory
SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
PROJECT_ROOT="$(dirname "$SCRIPT_DIR")"

# Default values
RUN_COVERAGE=true
RUN_PARALLEL=true
COVERAGE_THRESHOLD=95
OUTPUT_DIR="$PROJECT_ROOT/test-results"

# Parse command line arguments
while [[ $# -gt 0 ]]; do
    case $1 in
        --no-coverage)
            RUN_COVERAGE=false
            shift
            ;;
        --no-parallel)
            RUN_PARALLEL=false
            shift
            ;;
        --threshold)
            COVERAGE_THRESHOLD="$2"
            shift 2
            ;;
        --output-dir)
            OUTPUT_DIR="$2"
            shift 2
            ;;
        --help)
            echo "Usage: $0 [options]"
            echo "Options:"
            echo "  --no-coverage     Skip coverage analysis"
            echo "  --no-parallel     Run tests sequentially"
            echo "  --threshold N     Set coverage threshold (default: 95)"
            echo "  --output-dir DIR  Set output directory for reports"
            echo "  --help            Show this help"
            exit 0
            ;;
        *)
            echo "Unknown option: $1"
            exit 1
            ;;
    esac
done

# Ensure output directory exists
mkdir -p "$OUTPUT_DIR"

echo -e "${GREEN}🚀 Starting Zeke Test Suite${NC}"
echo "Project Root: $PROJECT_ROOT"
echo "Output Directory: $OUTPUT_DIR"
echo "Coverage Enabled: $RUN_COVERAGE"
echo "Parallel Enabled: $RUN_PARALLEL"
echo "Coverage Threshold: $COVERAGE_THRESHOLD%"
echo

cd "$PROJECT_ROOT"

# Check required tools
check_tool() {
    local tool=$1
    local install_cmd=$2
    
    if ! command -v "$tool" &> /dev/null; then
        echo -e "${RED}❌ $tool is not installed${NC}"
        echo -e "${YELLOW}Install with: $install_cmd${NC}"
        return 1
    fi
    echo -e "${GREEN}✅ $tool is available${NC}"
}

echo -e "${YELLOW}🔧 Checking required tools...${NC}"

# Check for essential tools
check_tool "cargo" "curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"

# Check for optional tools (install if missing)
install_if_missing() {
    local tool=$1
    local install_cmd=$2
    
    if ! command -v "$tool" &> /dev/null; then
        echo -e "${YELLOW}⚠️  $tool not found, installing...${NC}"
        eval "$install_cmd"
    else
        echo -e "${GREEN}✅ $tool is available${NC}"
    fi
}

if $RUN_COVERAGE; then
    install_if_missing "cargo-tarpaulin" "cargo install cargo-tarpaulin"
fi

if $RUN_PARALLEL; then
    install_if_missing "cargo-nextest" "cargo install cargo-nextest --locked"
fi

echo

# Clean previous test artifacts
echo -e "${YELLOW}🧹 Cleaning previous test artifacts...${NC}"
cargo clean
rm -rf "$OUTPUT_DIR"/*
echo -e "${GREEN}✅ Cleanup complete${NC}"
echo

# Build project
echo -e "${YELLOW}🔨 Building project...${NC}"
cargo build --workspace --all-targets
echo -e "${GREEN}✅ Build complete${NC}"
echo

# Run linting
echo -e "${YELLOW}🔍 Running lints...${NC}"
if command -v cargo-clippy &> /dev/null; then
    cargo clippy --workspace --all-targets -- -D warnings
    echo -e "${GREEN}✅ Clippy checks passed${NC}"
else
    echo -e "${YELLOW}⚠️  Clippy not available, skipping${NC}"
fi

# Check formatting
if command -v rustfmt &> /dev/null; then
    cargo fmt --all -- --check
    echo -e "${GREEN}✅ Formatting checks passed${NC}"
else
    echo -e "${YELLOW}⚠️  rustfmt not available, skipping${NC}"
fi
echo

# Run tests
if $RUN_PARALLEL && command -v cargo-nextest &> /dev/null; then
    echo -e "${YELLOW}🧪 Running tests with nextest (parallel)...${NC}"
    
    # Run with different profiles for different test types
    cargo nextest run --profile default --workspace --verbose \
        --test-output final \
        --status-level all \
        --final-status-level slow
    
    echo -e "${GREEN}✅ Parallel tests completed${NC}"
else
    echo -e "${YELLOW}🧪 Running tests with standard cargo test...${NC}"
    
    cargo test --workspace --verbose
    
    echo -e "${GREEN}✅ Tests completed${NC}"
fi
echo

# Run coverage analysis
if $RUN_COVERAGE && command -v cargo-tarpaulin &> /dev/null; then
    echo -e "${YELLOW}📊 Running coverage analysis...${NC}"
    
    # Run tarpaulin with comprehensive reporting
    cargo tarpaulin \
        --config tarpaulin.toml \
        --workspace \
        --engine llvm \
        --fail-under "$COVERAGE_THRESHOLD" \
        --timeout 300 \
        --verbose \
        --output-dir "$OUTPUT_DIR" || {
        
        echo -e "${RED}❌ Coverage analysis failed or threshold not met${NC}"
        echo -e "${YELLOW}Check coverage reports in: $OUTPUT_DIR${NC}"
        exit 1
    }
    
    echo -e "${GREEN}✅ Coverage analysis completed${NC}"
    echo -e "${GREEN}📊 Coverage reports generated in: $OUTPUT_DIR${NC}"
else
    echo -e "${YELLOW}⚠️  Coverage analysis skipped (tool not available or disabled)${NC}"
fi
echo

# Generate test summary
echo -e "${GREEN}📋 Test Summary${NC}"
echo "=================="

if [[ -f "$OUTPUT_DIR/tarpaulin-report.json" ]]; then
    # Parse coverage from JSON report
    coverage=$(jq -r '.files | map(.line_coverage) | add / length' "$OUTPUT_DIR/tarpaulin-report.json" 2>/dev/null || echo "N/A")
    echo "Overall Coverage: ${coverage}%"
fi

echo "Test Results Directory: $OUTPUT_DIR"

# List generated reports
if [[ -d "$OUTPUT_DIR" ]]; then
    echo "Generated Reports:"
    find "$OUTPUT_DIR" -type f -name "*.html" -o -name "*.json" -o -name "*.xml" -o -name "*.lcov" | while read -r file; do
        echo "  - $(basename "$file")"
    done
fi

echo
echo -e "${GREEN}🎉 All tests completed successfully!${NC}"

# Open coverage report if available (in GUI environments)
if [[ -f "$OUTPUT_DIR/tarpaulin-report.html" ]] && [[ -n "${DISPLAY:-}" ]] && command -v xdg-open &> /dev/null; then
    echo -e "${YELLOW}📂 Opening coverage report...${NC}"
    xdg-open "$OUTPUT_DIR/tarpaulin-report.html" &
fi