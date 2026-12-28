import { describe, expect, it } from 'vitest';
import { InputEvent } from './common';
import { native_ } from './symbols';

const eventOf = (native: object) => {
  const event = Object.create(InputEvent.prototype);
  event[native_] = native;
  return event as InputEvent;
};

describe('InputEvent on Linux', () => {
  it('has the inserted text as data, null when there is none', () => {
    expect(eventOf({ Files: null, Data: 'a', InputType: 'insertText' }).data).toBe('a');
    expect(eventOf({ Files: null, Data: '', InputType: 'deleteContentBackward' }).data).toBeNull();
    expect(eventOf({ Files: null, Data: '', InputType: 'insertCompositionText' }).data).toBe('');
  });

  it('has the chosen files of a file input', () => {
    expect(eventOf({ Files: ['/tmp/a.png', '/tmp/b.png'], Data: '/tmp/a.png' }).data).toEqual(['/tmp/a.png', '/tmp/b.png']);
  });
});
