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
  static native void nativeNodeSetDetails(long mason, long node, int role, boolean open);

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
  static native int nativeNodeLayoutDeltaInto(long mason,
                                              long node,
                                              long sinceEpoch,
                                              int[] outNodeIds,
                                              float[] outLayouts,
                                              long[] outMeta);

  @FastNative
  static native int nativeNodeComputeWithSizeAndLayoutDeltaInto(long mason,
                                                                long node,
                                                                float width,
                                                                float height,
                                                                long sinceEpoch,
                                                                int[] outNodeIds,
                                                                float[] outLayouts,
                                                                long[] outMeta);

  @FastNative
  static native int nativeNodeComputeAndLayoutDeltaInto(long mason,
                                                        long node,
                                                        long sinceEpoch,
                                                        int[] outNodeIds,
                                                        float[] outLayouts,
                                                        long[] outMeta);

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
