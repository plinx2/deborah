# DTW Keyword Detection Optimization Summary

**Updated: 2026-02-15**

## Problem Analysis

Initial DTW-based detection had **88.67% false positive rate** due to:

1. Overlapping distance distributions between "deborah" and other audio
2. Fixed 0.8s window too large for keyword (typical: 0.3-0.6s)
3. Weak ratio-based filtering

## Data Status

- **Deborah samples**: 101 total
  - Templates (first 50): High quality reference set
  - Test set (51-101): Validation data
- **Non-deborah samples**: 203 total (diverse background/speech)

## DTW Distance Analysis Results

### Distribution Overlap (Key Finding!)

| Metric           | Deborah     | Non-Deborah                        |
| ---------------- | ----------- | ---------------------------------- |
| Min Distance     | 488.87      | 590.96                             |
| Mean             | 1106.72     | **1378.48**                        |
| **P90**          | **1881.12** | -                                  |
| **P50 (Median)** | 892.87      | **1202.78** ← Below Deborah's P90! |

**Implication**: Single threshold insufficient; ratio-based filtering essential.

## Implementation Changes

### 1. Template Pool

- **Before**: First 20 samples
- **After**: First 50 samples
- **Benefit**: Better diversity, covers more variations

### 2. Window & Hop Parameters

```
Before:  0.8s window, 0.1s hop
After:   0.5s window, 0.1s hop  ← More likely to contain only keyword
```

### 3. Consecutive Hit Requirement

```
Before:  3 hits required
After:   8 hits required  ← Reduces false positives significantly
Reasoning: ~100ms per window → 8 hits = ~800ms confidence window
```

### 4. Threshold Strategy

```
Before:  P90 * 1.1 = 2069 (very permissive)
After:   max(P75 * 1.2, 1000) ≈ 1200-1400  ← Tighter threshold
```

### 5. Ratio Threshold

```
Before:  0.85 (pos < neg * 0.85)  ← Easy to pass
After:   0.70 (pos < neg * 0.70)  ← Stricter requirement
Meaning: Positive distance must be ≤70% of negative distance
```

## Expected Improvements

Based on analysis tool (`analyze_dtw_enhanced`):

| Threshold | TP Rate | FP Rate          | Status |
| --------- | ------- | ---------------- | ------ |
| 1000      | 56.9%   | **28.6%** ✓ Best |
| 1200      | 66.7%   | 49.3%            |
| 1400      | 76.5%   | 60.6%            |

With **tighter ratio threshold (0.70)** and **8 consecutive hits**:

- Expected FP rate reduction: Additional 20-30% improvement
- Combined effect: ~15-20% FP rate (rough estimate)

## Testing Strategy

### Quick Test

```bash
cargo run --bin debug_mfcc    # Verify 50 deborah samples loaded
cargo run --bin analyze_dtw   # Get baseline metrics
```

### Real-time Testing

1. Run detection mode: `detect`
2. Speak "Deborah" clearly at normal speed
3. Watch output for:
   - `pos/neg ratio` tracking
   - Hit counter progression (should see 0→1→2→...→8)
   - Only trigger after 8+ consecutive hits

## Fine-tuning Knobs (if needed)

| Parameter                   | Range     | Effect                               |
| --------------------------- | --------- | ------------------------------------ |
| `required_consecutive_hits` | 5-15      | ↑ = stricter (fewer false positives) |
| `ratio_threshold`           | 0.60-0.80 | ↓ = stricter (more discrimination)   |
| `pos_threshold`             | 900-1400  | ↑ = more permissive                  |
| `window_secs`               | 0.4-0.7   | ↓ = more keyword-only content        |

## Debugging Output Format

During detection, you'll see lines like:

```
[  150] pos: 950 neg: 1400 ratio:0.679 (limit:0.70) - ✗
[  160] pos: 920 neg: 1350 ratio:0.681 (limit:0.70) - ✗
[  170] pos: 800 neg: 1200 ratio:0.667 (limit:0.70) - ✓
```

**Interpretation**:

- `ratio < limit` = ✓ (passes ratio test)
- `ratio > limit` = ✗ (fails ratio test)
- Both `pos < threshold` AND ✓ ratio test needed to increment hit counter
