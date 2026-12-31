import { nextTick, onBeforeUnmount, watch, type Ref } from "vue";

const FOCUSABLE =
  'a[href], button:not([disabled]), input:not([disabled]), select:not([disabled]), textarea:not([disabled]), [tabindex]:not([tabindex="-1"])';

/**
 * Minimal modal focus management: move focus into the container when it
 * becomes active, trap Tab inside it, and restore focus to the previously
 * focused element when it closes.
 */
export function useFocusTrap(container: Ref<HTMLElement | null>, active: Ref<boolean>): void {
  let restoreTo: HTMLElement | null = null;

  function onKeydown(event: KeyboardEvent): void {
    if (event.key !== "Tab" || !container.value) return;
    const items = Array.from(container.value.querySelectorAll<HTMLElement>(FOCUSABLE)).filter(
      (el) => el.offsetParent !== null || el === document.activeElement,
    );
    if (items.length === 0) return;
    const first = items[0];
    const last = items[items.length - 1];
    if (event.shiftKey && document.activeElement === first) {
      event.preventDefault();
      last.focus();
    } else if (!event.shiftKey && document.activeElement === last) {
      event.preventDefault();
      first.focus();
    }
  }

  watch(
    active,
    async (isActive) => {
      if (isActive) {
        restoreTo = document.activeElement as HTMLElement | null;
        document.addEventListener("keydown", onKeydown, true);
        await nextTick();
        const preferred = container.value?.querySelector<HTMLElement>("[data-autofocus]");
        const items = container.value?.querySelectorAll<HTMLElement>(FOCUSABLE);
        (preferred ?? items?.[0] ?? container.value)?.focus?.();
      } else {
        document.removeEventListener("keydown", onKeydown, true);
        if (restoreTo && document.contains(restoreTo)) restoreTo.focus();
        restoreTo = null;
      }
    },
    { immediate: true },
  );

  onBeforeUnmount(() => {
    document.removeEventListener("keydown", onKeydown, true);
    if (restoreTo && document.contains(restoreTo)) restoreTo.focus();
  });
}
