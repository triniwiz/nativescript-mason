import { createItemContext, defineComponent, h, isKnownView, registerElement, ref, useItemTemplates, watch, type PropType } from 'nativescript-vue';
import { ObservableArray, type EventData, type ItemEventData, type View } from '@nativescript/core';
import { OrderedList, UnorderedList } from '@triniwiz/nativescript-masonkit';

const UL_TAG = 'MasonRecycledUl';
const OL_TAG = 'MasonRecycledOl';
const NO_CHILDREN = 8; // NSVViewFlags.NO_CHILDREN

export type MasonListTemplateSelector<T = any> = (item: T, index: number, items: T[] | ObservableArray<T>) => string | undefined;

function registerListElements(): void {
  if (!isKnownView(UL_TAG)) registerElement(UL_TAG, () => UnorderedList, { viewFlags: NO_CHILDREN });
  if (!isKnownView(OL_TAG)) registerElement(OL_TAG, () => OrderedList, { viewFlags: NO_CHILDREN });
}

/** Recycling list with slots as item templates. Needs nativescript-vue 3.1.2+. */
export const MasonList = defineComponent({
  name: 'MasonList',
  props: {
    items: {
      type: [Array, Object] as PropType<any[] | ObservableArray<any>>,
      validator: (value: unknown) => Array.isArray(value) || value instanceof ObservableArray,
    },
    itemTemplateSelector: Function as PropType<MasonListTemplateSelector>,
    /** Use an `OrderedList`. */
    ordered: Boolean,
  },
  setup(props, ctx) {
    if (typeof useItemTemplates !== 'function') {
      throw new Error('MasonList needs nativescript-vue 3.1.2 or later.');
    }
    registerListElements();

    const { itemTemplates, templateNameFor, renderCell, disposeCell, cellVNodes } = useItemTemplates({
      slots: ctx.slots,
      selectTemplate: (cell) => props.itemTemplateSelector?.(cell.item, cell.index, props.items),
      componentName: 'MasonList',
    });

    const list = ref<{ nativeView: any } | null>(null);

    const itemAt = (index: number) => {
      const items = props.items;
      return items instanceof ObservableArray ? items.getItem(index) : items?.[index];
    };

    function refresh() {
      // ObservableArray refreshes the list itself.
      if (props.items instanceof ObservableArray) return;
      list.value?.nativeView?.refresh();
    }

    watch(() => props.items, refresh, { deep: 1 });
    watch(() => props.itemTemplateSelector, refresh);

    function onItemLoading(event: ItemEventData) {
      event.view = renderCell(createItemContext(itemAt(event.index), event.index), event.view);
    }

    function onItemDisposed(event: EventData & { view: View }) {
      disposeCell(event.view);
    }

    const itemTemplateSelector = (item: any, index: number) => templateNameFor(createItemContext(item, index));

    ctx.expose({
      get nativeView() {
        return list.value?.nativeView;
      },
      refresh,
      scrollToIndex(index: number, animated = false) {
        const view = list.value?.nativeView;
        if (animated) view?.scrollToIndexAnimated(index);
        else view?.scrollToIndex(index);
      },
    });

    return () =>
      h(
        props.ordered ? OL_TAG : UL_TAG,
        {
          ref: list,
          items: props.items,
          itemTemplates,
          itemTemplateSelector,
          onItemLoading,
          onItemDisposed,
        },
        cellVNodes(),
      );
  },
});
