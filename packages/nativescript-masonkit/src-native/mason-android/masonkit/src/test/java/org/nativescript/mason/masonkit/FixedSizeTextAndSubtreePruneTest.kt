package org.nativescript.mason.masonkit

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import org.nativescript.mason.masonkit.enums.Position

class FixedSizeTextAndSubtreePruneTest {

  @Test
  fun definiteSizeTypesMatchPointsPercentAndCalcOnly() {
    assertTrue(isDefiniteSizeType(Dimension.Kind.Points.value))
    assertTrue(isDefiniteSizeType(Dimension.Kind.Percent.value))
    assertTrue(isDefiniteSizeType(StyleKeys.CALC_TYPE))

    assertFalse(isDefiniteSizeType(Dimension.Kind.Auto.value))
    assertFalse(isDefiniteSizeType(Dimension.Kind.MinContent.value))
    assertFalse(isDefiniteSizeType(Dimension.Kind.MaxContent.value))
    assertFalse(isDefiniteSizeType(Dimension.Kind.FitContent.value))
    assertFalse(isDefiniteSizeType(Dimension.Kind.FitContentPoints.value))
    assertFalse(isDefiniteSizeType(Dimension.Kind.FitContentPercent.value))
    assertFalse(isDefiniteSizeType(Dimension.Kind.Stretch.value))
    assertFalse(isDefiniteSizeType(Dimension.Kind.Content.value))
  }

  @Test
  fun fixedSizeTextBoxRequiresStrictPointsNoParentHostAndNoInlineBoxChildren() {
    val pts = Dimension.Kind.Points.value
    val pct = Dimension.Kind.Percent.value
    val calc = StyleKeys.CALC_TYPE
    val auto = Dimension.Kind.Auto.value

    assertTrue(isFixedSizeTextBox(pts, pts, hasParentTextHost = false))
    assertTrue(isFixedSizeTextBox(pts, pts, hasParentTextHost = false, hasInlineBoxChildren = false))

    // Percent and calc can depend on auto-sized ancestors and must NOT take the paint-only fast path.
    assertFalse(isFixedSizeTextBox(pct, pts, hasParentTextHost = false))
    assertFalse(isFixedSizeTextBox(pts, pct, hasParentTextHost = false))
    assertFalse(isFixedSizeTextBox(calc, pts, hasParentTextHost = false))
    assertFalse(isFixedSizeTextBox(pts, calc, hasParentTextHost = false))
    assertFalse(isFixedSizeTextBox(calc, pct, hasParentTextHost = false))

    // Inline-box children require layout positioning and must disable the fast path.
    assertFalse(isFixedSizeTextBox(pts, pts, hasParentTextHost = false, hasInlineBoxChildren = true))

    // Flattened inside a parent TextContainer must never skip parent invalidation.
    assertFalse(isFixedSizeTextBox(pts, pts, hasParentTextHost = true))

    // Either axis auto/intrinsic requires layout invalidation.
    assertFalse(isFixedSizeTextBox(auto, pts, hasParentTextHost = false))
    assertFalse(isFixedSizeTextBox(pts, auto, hasParentTextHost = false))
    assertFalse(isFixedSizeTextBox(auto, auto, hasParentTextHost = false))
    assertFalse(isFixedSizeTextBox(Dimension.Kind.MaxContent.value, pts, hasParentTextHost = false))
  }

  @Test
  fun cleanSubtreePruningGuardsEverySafetyCondition() {
    val base = SubtreePruneContext()
    assertTrue(canPruneCleanSubtree(base))

    // Every single guard must independently disable pruning.
    assertFalse(canPruneCleanSubtree(base.copy(isRoot = true)))
    assertFalse(canPruneCleanSubtree(base.copy(isPlainContainer = false)))
    assertFalse(canPruneCleanSubtree(base.copy(subtreeDirty = true)))
    assertFalse(canPruneCleanSubtree(base.copy(sameTreeSlot = false)))
    assertFalse(canPruneCleanSubtree(base.copy(skipMeasureAndLayout = false)))
    assertFalse(canPruneCleanSubtree(base.copy(sameContentSize = false)))
    assertFalse(canPruneCleanSubtree(base.copy(sameChildCount = false)))
    assertFalse(canPruneCleanSubtree(base.copy(hasOffset = true)))
    assertFalse(canPruneCleanSubtree(base.copy(hasSpecialDescendant = true)))
    assertFalse(canPruneCleanSubtree(base.copy(isSpecialNode = true)))
    assertFalse(canPruneCleanSubtree(base.copy(hasAdjacentFloat = true)))
  }

  @Test
  fun positionAbsoluteIsSpecialLayoutPositionAndDisablesAncestorPruning() {
    assertTrue(isSpecialLayoutPosition(Position.Absolute))
    assertTrue(isSpecialLayoutPosition(Position.Fixed))
    assertTrue(isSpecialLayoutPosition(Position.Sticky))
    assertFalse(isSpecialLayoutPosition(Position.Static))
    assertFalse(isSpecialLayoutPosition(Position.Relative))

    // When a descendant has Position.Absolute, its ancestor gets hasSpecialDescendant = true
    // and canPruneCleanSubtree must return false.
    assertFalse(canPruneCleanSubtree(SubtreePruneContext(hasSpecialDescendant = true)))
    assertFalse(canPruneCleanSubtree(SubtreePruneContext(isSpecialNode = isSpecialLayoutPosition(Position.Absolute))))
  }
}
