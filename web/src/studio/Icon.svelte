<script lang="ts" module>
  const PATHS = {
    monitor: 'M3 4h18v12H3z M8 20h8 M12 16v4', media: 'M3 5h18v14H3z M3 15l5-5 4 4 3-3 6 6 M15.5 9.5v.1', layout: 'M3 4h18v16H3z M3 15h18 M14 4v11', calendar: 'M4 6h16v14H4z M4 10h16 M8 3v4 M16 3v4',
    devices: 'M3 5h12v9H3z M6 18h6 M9 14v4 M17 9h4v11h-4z', history: 'M4 12a8 8 0 1 0 2.5-5.8L4 8.5 M4 4v4.5h4.5 M12 8v4.5l3 2', alarm: 'M12 3 22 20.5H2Z M12 10v5 M12 17.6v.1', send: 'M4 12 20 4l-5 16-3.5-6.5z M11.5 13.5 20 4',
    plus: 'M12 5v14 M5 12h14', trash: 'M5 7h14 M10 7V4h4v3 M7 7l1 13h8l1-13 M10.5 11v5 M13.5 11v5', play: 'M7 5l12 7-12 7z', pause: 'M8 5v14 M16 5v14', close: 'M6 6l12 12 M18 6 6 18', search: 'M10.5 4a6.5 6.5 0 1 0 0 13 6.5 6.5 0 0 0 0-13z M15.5 15.5 20 20',
    text: 'M5 6V5h14v1 M12 5v14 M9 19h6', ticker: 'M3 8h18v8H3z M7 12h7 M17 10l2 2-2 2', clock: 'M12 4a8 8 0 1 0 0 16 8 8 0 0 0 0-16z M12 8v4.5l3 2', undo: 'M8 5 4 9l4 4 M4 9h10a5.5 5.5 0 0 1 0 11H9', left: 'M14 6l-6 6 6 6', right: 'M10 6l6 6-6 6', upload: 'M12 16V5 M7.5 9.5 12 5l4.5 4.5 M5 19h14',
    check: 'M5 12.5 10 17 19 7', edit: 'M4 20l1-4L16 5l3 3L8 19z', eye: 'M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12z M12 9.5a2.5 2.5 0 1 0 0 5 2.5 2.5 0 0 0 0-5z', out: 'M10 4H5v16h5 M14 8l4 4-4 4 M18 12H9', film: 'M4 5h16v14H4z M8 5v14 M16 5v14 M4 12h16', front: 'M8 8h12v12H8z M4 16V4h12', key: 'M8 11a4 4 0 1 0 0 8 4 4 0 0 0 0-8z M11 12l8-8 M16 7l3 3',
  }
  export type IconName = keyof typeof PATHS
</script>
<script lang="ts">
  let { name, size = 18 }: { name: IconName; size?: number } = $props()
</script>
<svg width={size} height={size} viewBox="0 0 24 24" aria-hidden="true"><path d={PATHS[name]} /></svg>
<style>svg { flex: none; fill: none; stroke: currentColor; stroke-width: 1.9; stroke-linecap: round; stroke-linejoin: round; }</style>
