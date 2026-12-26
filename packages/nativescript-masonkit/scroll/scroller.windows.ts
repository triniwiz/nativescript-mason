import { Xaml } from '../winui';

/** A vertical ScrollViewer around a Mason element. */
export function createScroller(content: any): any {
  // ScrollViewer is the element in the parent's visual tree; the Mason content view is its Content.
  const scroller = new Xaml.Controls.ScrollViewer();
  // Vertical scroll only (matches the common `overflowY: 'scroll'`). Horizontal scrolling would
  // hand the content an INFINITE available width, collapsing `1fr`/flex/percent widths to 0 (blank
  // render). Disabling it constrains the content to the viewport width so Mason can resolve widths.
  scroller.HorizontalScrollMode = Xaml.Controls.ScrollMode.Disabled;
  scroller.HorizontalScrollBarVisibility = Xaml.Controls.ScrollBarVisibility.Disabled;
  scroller.VerticalScrollMode = Xaml.Controls.ScrollMode.Auto;
  scroller.VerticalScrollBarVisibility = Xaml.Controls.ScrollBarVisibility.Auto;
  // Stretch the Mason content view to the full viewport width (default is Left = sized-to-content).
  scroller.HorizontalContentAlignment = Xaml.HorizontalAlignment.Stretch;
  scroller.Content = content;
  return scroller;
}
