package org.nativescript.mason.masonkit;

import dalvik.annotation.optimization.CriticalNative;
import dalvik.annotation.optimization.FastNative;

public class NativeHelpers {
  static {
    initLib();
  }

  static boolean didInit;


  static void initLib() {
    if (didInit) {
      return;
    }
    didInit = true;
    System.loadLibrary("masonnative");
  }


  /* Node */

  @CriticalNative
  static native long nativeNodeNew(
    long mason, boolean isAnonymous
  );

  @CriticalNative
  static native long nativeNodeNewText(
    long mason, boolean isAnonymous
  );

  @FastNative
  static native long nativeNodeNewWithChildren(
    long mason,
    long[] children
  );

  @CriticalNative
  static native long nativeNodeNewWithContext(
    long mason,
    int context,
    boolean isAnonymous
  );

  @CriticalNative
  static native long nativeNodeNewTextWithContext(
    long mason,
    int context,
    boolean isAnonymous
  );

  @CriticalNative
  static native long nativeNodeNewLineBreak(long mason);

  @CriticalNative
  static native long nativeNodeNewLineBreakWithContext(long mason,
                                                       int context);

  @CriticalNative
  static native void nativeNodeDestroy(long mason);

  // FastNative, not CriticalNative: these enter Mason's compute pass, which for any
  // measure-function leaf (e.g. text) synchronously calls back into Java via a full
  // JNIEnv (see NodeMeasure::measure in mason-core). CriticalNative methods receive no
  // JNIEnv and must never call back into the JVM, so these need the FastNative contract.
  @FastNative
  static native void nativeNodeCompute(long mason, long node);

  @FastNative
  static native void nativeNodeComputeSize(long mason, long node, long size);

  @FastNative
  static native void nativeNodeComputeWH(long mason, long node, float width, float height);

  @FastNative
  static native void nativeNodeComputeMaxContent(long mason, long node);

  @FastNative
  static native void nativeNodeComputeMinContent(long mason, long node);

  @CriticalNative
  static native void nativeNodeAddChild(long mason, long node, long child);

  @CriticalNative
  static native void nativeNodeAddChildAt(long mason, long node, long child, int index);

  @CriticalNative
  static native long nativeNodeReplaceChildAt(long mason, long node, long child, int index);

  @CriticalNative
  static native void nativeNodeInsertChildBefore(long mason, long node, long child, long reference);

  @CriticalNative
  static native void nativeNodeInsertChildAfter(long mason, long node, long child, long reference);

  @CriticalNative
  static native long nativeNodeGetChildAt(long mason, long node, int index);

  @CriticalNative
  static native int nativeNodeGetChildCount(long mason, long node);

  @CriticalNative
  static native void nativeNodeMarkDirty(long mason, long node);

  // <details>/<summary> role (0 none, 1 details, 2 summary) and whether a details is open.
  @CriticalNative
  static native void nativeNodeSetDetails(long mason, long node, int role, boolean open);

  // Scroll offsets come back as the x and y float bits, NaN without scroll snap.
  @CriticalNative
  static native long nativeNodeSnapScroll(
    long mason, long node, float fromX, float fromY, float toX, float toY, float maxX, float maxY, boolean directional);

  @CriticalNative
  static native long nativeNodeResnapScroll(long mason, long node, float x, float y, float maxX, float maxY);

  // scroll-padding for edges 0 to 3 (top, right, bottom, left), scroll-margin for 4 to 7.
  @CriticalNative
  static native float nativeNodeScrollEdge(long mason, long node, int edge);

  // An inline element's left and right margins, or its top and bottom ones, packed the same way.
  @CriticalNative
  static native long nativeNodeInlineMargins(long mason, long node, float basis, boolean vertical);

  // A table track's cells as x, y, width and height; null when its background fills its box.
  @FastNative
  static native float[] nativeNodeTableBackdrop(long mason, long node);

  // Keeps the node's transform for nativeNodePlacedIn3d; whether it is a 3D one.
  static native boolean nativeNodeSetTransform(
    long mason, long node, String value, float em, float rem, float viewportWidth, float viewportHeight, float scale);

  // How the node is drawn in 3D: flags, depth and a row-major 3x3 matrix (see mason_core::Placed). False when nothing is.
  @FastNative
  static native boolean nativeNodePlacedIn3d(long mason, long node, float[] out);

  // How far a sticky box laid out at (x, y) in the scroller is held, packed as the scroll offsets are.
  @CriticalNative
  static native long nativeNodeStickyShift(
    long mason, long node, long scroller, float x, float y, float offsetX, float offsetY);

  @CriticalNative
  static native void nativeNodeSetStretchRoot(long mason, long node, boolean value);

  @CriticalNative
  static native boolean nativeNodeDirty(long mason, long node);

  @CriticalNative
  static native void nativeNodeRemoveChildren(long mason, long node);

  @CriticalNative
  static native long nativeNodeRemoveChildAt(long mason, long node, int index);

  @CriticalNative
  static native long nativeNodeRemoveChild(long mason, long node, long child);

  @CriticalNative
  static native long nativeNodeSetStyle(long mason, long node, long style);

  @CriticalNative
  static native void nativeNodeRemoveContext(long mason, long node);

  @FastNative
  static native float[] nativeNodeComputeWithSizeAndLayout(long mason,
                                                           long node,
                                                           float width,
                                                           float height);

  @FastNative
  static native long[] nativeNodeGetChildren(long mason, long node);

  @FastNative
  static native float[] nativeNodeLayout(long mason, long node);

  @FastNative
  static native int nativeNodeLayoutInto(long mason, long node, float[] output);

  @FastNative
  static native int nativeNodeComputeWithSizeAndLayoutInto(long mason,
                                                           long node,
                                                           float width,
                                                           float height,
                                                           float[] output);

  @FastNative
  static native long[] nativeNodeGetFloatRectWithIds(long mason, long node);

  @FastNative
  static native int[] nativeNodeGetFloatRectAndroidIds(long mason, long node);

  @FastNative
  static native float[] nativeNodeGetFloatRects(long mason, long node);

  // Margin-box float exclusions in the container's content box: [left, top, width, height, side]*.
  @FastNative
  static native float[] nativeNodeGetFloatExclusions(long mason, long node);

  @CriticalNative
  static native void nativeNodeSetContext(long mason, long node, int measureFunc);

  @FastNative
  static native float[] nativeNodeComputeAndLayout(long mason, long node);

  @FastNative
  static native void nativeNodeSetChildren(
    long mason,
    long node,
    long[] children
  );

  @FastNative
  static native void nativeNodeSetSegments(long masonPtr, long nodePtr, InlineSegment[] segments);

  @FastNative
  static native void nativeNodeSetSegmentsPacked(long masonPtr, long nodePtr, float[] floats, long[] longs, int[] kinds);

  @CriticalNative
  static native void nativeSetAndroidNode(long masonPtr, long nodePtr, int node);

  @CriticalNative
  static native long nativeNodeNewImage(
    long mason
  );

  @CriticalNative
  static native long nativeNodeNewImageWithContext(
    long mason,
    int context
  );

  @CriticalNative
  static native long nativeNodeNewListItem(
    long mason
  );

  @CriticalNative
  static native long nativeNodeNewListItemWithContext(
    long mason,
    int context
  );

  @CriticalNative
  static native long nativeNodeNewButton(
    long mason
  );

  @CriticalNative
  static native long nativeNodeNewButtonWithContext(
    long mason,
    int context
  );

  @FastNative
  static native int nativeGetStateBuffer(long mason, long node);

  static native String nativeSystemProperty(String name);


  /* Node */

}
