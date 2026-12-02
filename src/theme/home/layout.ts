/**
 * The home tab: the dotted window backdrop itself, not a card. Its content is one centred column
 * the prompt and the documents share, and the column is the `home` container its sections lay
 * themselves out by.
 */
export default {
  slots: {
    root: 'flex min-h-0 flex-1 bg-canvas text-surface dot-grid',
    main: '@container/home flex min-h-0 min-w-0 flex-1 flex-col overflow-x-hidden overflow-y-auto',
    content: 'mx-auto flex w-full max-w-[1120px] flex-col px-5 pt-[34px] pb-[30px] xl:px-0'
  }
} as const
