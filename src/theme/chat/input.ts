/**
 * The chat's message box, here and on Home: a card on the panel holding the field, the images
 * and files attached to it, and a toolbar whose send button carries the accent.
 */
export default {
  slots: {
    root: '@container/composer shrink-0 px-3 pt-1 pb-3',
    /** Over the input group's own border, radius, and focus ring. */
    group:
      'border-0 bg-panel ring-1 ring-inset ring-border focus-within:ring-2 focus-within:ring-accent/35',
    /** The first prompt's field and the bar holding its send button, stacked unless inline. */
    control: '',
    toolbar: '',
    /**
     * The chat composer's toolbar wraps rather than letting its model area run under the buttons
     * beside it; a narrow composer gives the model area a row of its own below them.
     */
    composerToolbar: 'h-auto min-h-7 flex-wrap gap-y-1',
    composerModel: '@max-md/composer:order-last @max-md/composer:basis-full',
    /** The model picker and what the chosen model or coding agent offers beside it. */
    model: '@container flex min-w-0 items-center',
    /** A first prompt's text field, which grows with what is written up to its maximum. */
    field:
      'block max-h-60 min-h-16 w-full resize-none bg-transparent px-3 pt-2.5 text-sm leading-relaxed text-surface outline-none field-sizing-content placeholder:text-muted',
    send: 'rounded-field! bg-accent text-on-accent hover:bg-accent/90 hover:text-on-accent disabled:bg-panel-field disabled:text-muted disabled:opacity-100 disabled:hover:bg-panel-field disabled:hover:text-muted',
    sendIcon: 'size-3.5',
    stop: 'rounded-lg border border-border',
    stopIcon: 'size-3',
    attachments: 'flex flex-wrap gap-1.5',
    image:
      'flex max-w-full min-w-0 items-center gap-2 rounded-lg border border-border bg-panel-field p-1.5',
    imageThumb: 'size-10 shrink-0 rounded-md border border-border object-cover',
    imageName: 'min-w-0 flex-1 truncate text-[10px] text-surface',
    /** A text file attached to the message, beside the images. */
    file: 'flex max-w-full min-w-0 items-center gap-2 rounded-lg border border-border bg-panel-field p-1.5',
    fileIcon:
      'flex size-10 shrink-0 items-center justify-center rounded-md border border-border bg-panel text-muted',
    fileName: 'min-w-0 flex-1 truncate text-[10px] text-surface'
  },
  variants: {
    /** A field on the panel, or the card the Home prompt sits on. */
    surface: {
      field: { group: 'elevation-card' },
      card: {}
    },
    /** A first prompt on one line, such as the canvas's: the field with its send button beside it. */
    inline: {
      true: {
        group: 'flex items-end',
        control: 'flex-1',
        toolbar: 'h-auto py-1.5',
        field: 'max-h-40 min-h-0 py-2.5'
      }
    }
  },
  defaultVariants: {
    surface: 'field' as const
  }
} as const
