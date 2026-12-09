const size = defineVars("Size", {
  "radius/control": 8,
  "radius/card": 12,
  "space/sm": 8,
  "space/md": 16,
  "space/lg": 24
})
const theme = defineVars(
  "Theme",
  {
    "color/surface": "#FFFFFF",
    "color/border": "#E1E4EA",
    "color/text": "#191C21",
    "color/text-muted": "#5A616E",
    "color/primary": "#3451D1",
    "color/on-primary": "#FFFFFF",
    "color/secondary": "#E9ECF2"
  },
  { mode: "Light" }
)
const dark = defineMode(theme, "Dark", {
  "color/surface": "#1A1D23",
  "color/border": "#2D323B",
  "color/text": "#F1F3F6",
  "color/text-muted": "#A2A9B5",
  "color/primary": "#8098F7",
  "color/on-primary": "#0D1222",
  "color/secondary": "#272B33"
})

return <>
<Button.Root name="Button" flex="row" gap={16} p={20}>
  <Component name="Variant=Primary" flex="row" justify="center" items="center" bg={theme["color/primary"]} roundedTL={size["radius/control"]} roundedTR={size["radius/control"]} roundedBR={size["radius/control"]} roundedBL={size["radius/control"]} py={10} px={size["space/md"]}>
    <Text name="Label" color={theme["color/on-primary"]} weight="medium" fontFeatures={{ liga: true, calt: true }}>Button</Text>
  </Component>
  <Component name="Variant=Secondary" flex="row" justify="center" items="center" bg={theme["color/secondary"]} roundedTL={size["radius/control"]} roundedTR={size["radius/control"]} roundedBR={size["radius/control"]} roundedBL={size["radius/control"]} py={10} px={size["space/md"]}>
    <Text name="Label" color={theme["color/text"]} weight="medium" fontFeatures={{ liga: true, calt: true }}>Button</Text>
  </Component>
</Button.Root>

<Component name="Card" y={160} flex="col" w={320} gap={size["space/md"]} bg={theme["color/surface"]} stroke={theme["color/border"]} roundedTL={size["radius/card"]} roundedTR={size["radius/card"]} roundedBR={size["radius/card"]} roundedBL={size["radius/card"]} p={size["space/lg"]}>
  <Text name="Title" w="fill" color={theme["color/text"]} size={18} weight={600} fontFeatures={{ liga: true, calt: true }}>Card title</Text>
  <Frame name="Content" flex="col" w="fill" gap={size["space/sm"]} overflow="hidden">
    <Text name="Body" w="fill" color={theme["color/text-muted"]} fontFeatures={{ liga: true, calt: true }}>Slots hold content that each card chooses for itself.</Text>
  </Frame>
  <Frame name="Actions" flex="row" w="fill" gap={size["space/sm"]} overflow="hidden">
    <Frame name="Variant=Primary" flex="row" justify="center" items="center" bg={theme["color/primary"]} roundedTL={size["radius/control"]} roundedTR={size["radius/control"]} roundedBR={size["radius/control"]} roundedBL={size["radius/control"]} py={10} px={size["space/md"]}>
      <Text name="Label" color={theme["color/on-primary"]} weight="medium" fontFeatures={{ liga: true, calt: true }}>Button</Text>
    </Frame>
  </Frame>
</Component>
</>