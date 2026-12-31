import './core-host';
import { unsetValue } from '@nativescript/core';
import type { CssAnimationProperty, Style, View } from '@nativescript/core';
import { KeyframeAnimation } from '@nativescript/core/ui/animation/keyframe-animation';
import { rotateProperty, scaleXProperty, scaleYProperty, translateXProperty, translateYProperty } from '@nativescript/core/ui/styling/style-properties';
import {
  cubicBezier,
  easing,
  interpolateNumber,
  interpolatePositionList,
  interpolateSizeList,
  nextFrame,
  sampleTrack,
  splitKeyframeTransforms,
  type KeyframeInterpolate,
  type KeyframeTrack,
} from '@triniwiz/mason-core/css-keyframe-engine';

export { cubicBezier, easing, interpolatePositionList, interpolateSizeList, nextFrame, sampleTrack };

/**
 * CSS keyframes for properties MasonKit draws itself.
 *
 * Core plays each keyframe interval with its native Animation, which only knows opacity,
 * background-color, transforms, width and height. MasonKit's animatable properties are taken
 * out of core's keyframes and interpolated every frame on the same timeline instead: delay,
 * duration, iterations, each interval's timing function and `animation-fill-mode`.
 */

type Track = KeyframeTrack<CssAnimationProperty<Style, string>>;

const animatable = new Map<string, { property: CssAnimationProperty<Style, string>; interpolate: KeyframeInterpolate; initial: string }>();

/** Lets keyframes animate [property] with [interpolate]; [initial] is its CSS initial value. */
export function registerKeyframeProperty(property: CssAnimationProperty<Style, string>, interpolate: KeyframeInterpolate, initial: string) {
  animatable.set(property.name, { property, interpolate, initial });
}

// What core's native Animation plays. A keyframe interval with none of these is skipped by core
// at once, so its time would be lost.
const CORE_ANIMATED = ['backgroundColor', 'scale', 'translate', 'rotate', 'opacity', 'width', 'height'];

// ---------------------------------------------------------------------------------------------
// Playing alongside core

const driver_ = Symbol('mason:keyframeDriver');
const tracks_ = Symbol('mason:keyframeTracks');

class KeyframeDriver {
  private stopped = false;
  private startTime = 0;
  private readonly bases: string[];
  private readonly intervalEnds: number[] = [];
  private readonly curves: ((t: number) => number)[] = [];

  constructor(
    private readonly view: View,
    private readonly tracks: Track[],
    private readonly total: number,
    private readonly delay: number,
    private readonly iterations: number,
    private readonly forwards: boolean,
    segments: any[],
  ) {
    const style = view.style as any;
    this.bases = tracks.map((track) => {
      const value = style[track.property.name];
      return typeof value === 'string' && value.trim() ? value : animatable.get(track.property.name)!.initial;
    });
    // Core has already moved each keyframe's timing function onto the interval that keyframe
    // starts, so an interval's own curve is the one to use.
    let time = 0;
    for (const segment of segments) {
      time += segment.duration;
      this.intervalEnds.push(time);
      this.curves.push(easing(segment.curve));
    }
  }

  /** The curve of the interval starting at [start]: the first one ending after it. */
  private curveAt = (start: number) => {
    // Skips the 0.01 ms interval core gives a 0% keyframe.
    const index = this.intervalEnds.findIndex((end) => end > start + 1);
    return this.curves[index === -1 ? this.curves.length - 1 : index];
  };

  start(onFinish: () => void) {
    this.startTime = Date.now();
    const tick = () => {
      if (this.stopped) {
        return;
      }
      const elapsed = Date.now() - this.startTime - this.delay;
      if (elapsed < 0) {
        nextFrame(tick);
        return;
      }
      const iteration = this.total > 0 ? Math.floor(elapsed / this.total) : this.iterations;
      if (iteration >= this.iterations) {
        this.apply(this.total);
        this.finish(!this.forwards);
        onFinish();
        return;
      }
      this.apply(elapsed - iteration * this.total);
      nextFrame(tick);
    };
    tick();
  }

  private apply(time: number) {
    const style = this.view.style as any;
    this.tracks.forEach((track, i) => {
      const value = sampleTrack(track, this.bases[i], this.total, time, this.curveAt);
      if (style[track.property.keyframe] !== value) {
        style[track.property.keyframe] = value;
      }
    });
  }

  finish(reset: boolean) {
    this.stopped = true;
    if (reset) {
      const style = this.view.style as any;
      for (const track of this.tracks) {
        style[track.property.keyframe] = unsetValue;
      }
    }
  }
}

/** Takes MasonKit's properties out of core's keyframe intervals, as tracks with stop times. */
function extractTracks(segments: any[]): { tracks: Track[]; total: number } {
  const byName = new Map<string, Track>();
  let time = 0;
  for (const segment of segments) {
    time += segment.duration;
    for (const [name, entry] of animatable) {
      if (name in segment) {
        let track = byName.get(name);
        if (!track) {
          track = { property: entry.property, interpolate: entry.interpolate, stops: [] };
          byName.set(name, track);
        }
        // Core gives a 0% keyframe a 0.01 ms interval; it is still the start.
        track.stops.push([segment === segments[0] && segment.duration <= 1 ? 0 : time, String(segment[name])]);
        delete segment[name];
      }
    }
  }
  return { tracks: [...byName.values()], total: time };
}

/**
 * Keeps every interval timed for core: an interval left with nothing core can animate is
 * skipped at once, so it holds the previous interval's values instead.
 */
function holdEmptyIntervals(segments: any[]) {
  let previous: Record<string, unknown> = {};
  for (const segment of segments) {
    const present = CORE_ANIMATED.filter((name) => name in segment);
    if (present.length === 0) {
      Object.assign(segment, previous);
    } else {
      previous = { ...previous, ...Object.fromEntries(present.map((name) => [name, segment[name]])) };
    }
  }
}

if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) {
  registerKeyframeProperty(rotateProperty as never, interpolateNumber, '0');
  registerKeyframeProperty(scaleXProperty as never, interpolateNumber, '1');
  registerKeyframeProperty(scaleYProperty as never, interpolateNumber, '1');
  registerKeyframeProperty(translateXProperty as never, interpolateNumber, '0');
  registerKeyframeProperty(translateYProperty as never, interpolateNumber, '0');
}

/**
 * Windows: View.animate()'s scale, rotate and translate, played per frame on the View properties
 * (core's storyboards target a transform that doesn't show on a Mason view).
 */
export function animateTransforms(view: View, options: any): { done: Promise<void>; cancel: () => void } {
  const v = view as any;
  const tracks: { name: string; from: number; to: number }[] = [];
  const add = (name: string, to: unknown, initial: number) => {
    if (typeof to === 'number' && Number.isFinite(to)) tracks.push({ name, from: typeof v[name] === 'number' ? v[name] : initial, to });
  };
  const rotate = options.rotate;
  add('rotate', typeof rotate === 'object' ? rotate?.z : rotate, 0);
  add('scaleX', options.scale?.x, 1);
  add('scaleY', options.scale?.y, 1);
  add('translateX', options.translate?.x, 0);
  add('translateY', options.translate?.y, 0);
  const duration = typeof options.duration === 'number' ? options.duration : 300;
  const delay = typeof options.delay === 'number' ? options.delay : 0;
  const iterations = typeof options.iterations === 'number' && options.iterations > 0 ? options.iterations : 1;
  const curve = easing(options.curve);
  let stopped = false;
  let resolve: () => void;
  const done = new Promise<void>((r) => (resolve = r));
  const set = (t: number) => {
    for (const track of tracks) v[track.name] = track.from + (track.to - track.from) * t;
  };
  const start = Date.now();
  const tick = () => {
    if (stopped) return;
    const elapsed = Date.now() - start - delay;
    if (elapsed < 0) {
      nextFrame(tick);
      return;
    }
    const iteration = duration > 0 ? Math.floor(elapsed / duration) : iterations;
    if (iteration >= iterations) {
      set(1);
      resolve();
      return;
    }
    set(curve((elapsed - iteration * duration) / duration));
    nextFrame(tick);
  };
  tick();
  return {
    done,
    cancel: () => {
      stopped = true;
      resolve();
    },
  };
}

let installed = false;

/** Installs the keyframe hooks once. */
export function installKeyframes() {
  if (installed) {
    return;
  }
  installed = true;
  const proto = KeyframeAnimation.prototype as any;
  const play = proto.play;
  const cancel = proto.cancel;

  proto.play = function (this: any, view: View) {
    // The keyframe intervals are shared by every play of this animation, so take the tracks
    // out once.
    if (this[tracks_] === undefined) {
      if (__WINDOWS__ || __LINUX__ || __HARMONYOS__) splitKeyframeTransforms(this.animations);
      this[tracks_] = extractTracks(this.animations);
      if (this[tracks_].tracks.length) {
        holdEmptyIntervals(this.animations);
      }
    }
    const { tracks, total } = this[tracks_] as { tracks: Track[]; total: number };
    if (!tracks.length) {
      return play.call(this, view);
    }
    const hasCoreWork = this.animations.some((segment: any) => CORE_ANIMATED.some((name) => name in segment));
    let finishDriver: () => void;
    const driverDone = new Promise<void>((resolve) => (finishDriver = resolve));
    const driver = new KeyframeDriver(view, tracks, total, this.delay ?? 0, this.iterations ?? 1, !!this._isForwards, this.animations);
    this[driver_] = driver;
    driver.start(() => finishDriver());
    if (!hasCoreWork) {
      this._isPlaying = true;
      return driverDone.then(() => {
        this._isPlaying = false;
      });
    }
    return Promise.all([play.call(this, view), driverDone]).then(() => undefined);
  };

  proto.cancel = function (this: any) {
    const driver: KeyframeDriver | undefined = this[driver_];
    if (driver) {
      driver.finish(true);
      this[driver_] = undefined;
    }
    if (this._nativeAnimations?.length || !driver) {
      return cancel.call(this);
    }
    this._isPlaying = false;
  };
}
