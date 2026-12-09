const mode = defineVars(
  "Mode",
  {
    "--background": "#F2F3F0",
    "--border": "#CBCCC9",
    "--radius-none": 0,
    "--muted-foreground": "#666666",
    "--color-success": "#DFE6E1",
    "--radius-pill": 999,
    "--color-success-foreground": "#004D1A",
    "--foreground": "#111111",
    "--color-warning": "#E9E3D8",
    "--color-warning-foreground": "#804200",
    "--secondary": "#E7E8E5",
    "--secondary-foreground": "#111111"
  },
  { mode: "Light" }
)
const dark = defineMode(mode, "Dark", {
  "--background": "#111111",
  "--border": "#2E2E2E",
  "--muted-foreground": "#B8B9B6",
  "--color-success": "#222924",
  "--color-success-foreground": "#B6FFCE",
  "--foreground": "#FFFFFF",
  "--color-warning": "#291C0F",
  "--color-warning-foreground": "#FF8400",
  "--secondary": "#2E2E2E",
  "--secondary-foreground": "#FFFFFF"
})

return <Frame name="Step 2 Frame" x={-342.4820139771605} y={300} flex="col" w={1440} overflow="hidden" mode={dark}>
  <Frame name="table" flex="col" w="fill" items="center" bg={mode["--background"]} stroke={mode["--border"]} rounded={mode["--radius-none"]}>
    <Frame name="headerRow" flex="row" w="fill" items="center" stroke={mode["--border"]} strokeWeights={{ top: 0, right: 0, bottom: 1, left: 0 }}>
      <Frame name="statusHeader" flex="row" w={160} gap={8} items="center" p={12}>
        <Text name="Label" grow={1} color={mode["--muted-foreground"]} font="JetBrains Mono" lineHeight="142.85714285714286%" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>Status</Text>
      </Frame>
      <Frame name="nameHeader" flex="row" w={240} gap={8} items="center" p={12}>
        <Text name="Label" grow={1} color={mode["--muted-foreground"]} font="JetBrains Mono" lineHeight="142.85714285714286%" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>Name</Text>
      </Frame>
      <Frame name="descHeader" flex="row" w={800} grow={1} gap={8} items="center" p={12}>
        <Text name="Label" grow={1} color={mode["--muted-foreground"]} font="JetBrains Mono" lineHeight="142.85714285714286%" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>Description</Text>
      </Frame>
      <Frame name="dateHeader" flex="row" w={240} gap={8} items="center" p={12}>
        <Text name="Label" grow={1} color={mode["--muted-foreground"]} font="JetBrains Mono" lineHeight="142.85714285714286%" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>Return date</Text>
      </Frame>
    </Frame>
    <Frame name="row1" flex="row" w="fill" items="center" stroke={mode["--border"]} strokeWeights={{ top: 0, right: 0, bottom: 1, left: 0 }}>
      <Frame name="cell1_1" flex="row" w={160} gap={8} items="center" p={12}>
        <Frame name="label1" flex="row" gap={4} justify="center" items="center" p={8} bg={mode["--color-success"]} rounded={mode["--radius-pill"]}>
          <Frame name="icon-Star-2" w={16} h={16} fills={[solid("#FFFFFF", { visible: false })]} overflow="hidden" visible={false}>
            <Vector name="Vector 2134" x={1.8756510019302368} y={1.89599609375} w={12.25} h={12.250665664672852} stroke={mode["--color-success-foreground"]} strokeAlign="center" paths={[
              {
                windingRule: "NONZERO",
                data: "M6.124666666666667 0L4.251333333333333 4.250666319000549L0 6.124666165724286L4.251333333333333 7.998666012448023L6.124666666666667 12.250665664672852L7.9993333333333325 7.999332679060163L12.25 6.125332832336427L7.9993333333333325 4.25133298561269L6.124666666666667 0Z"
              }
            ]} />
          </Frame>
          <Text name="Text" color={mode["--color-success-foreground"]} font="JetBrains Mono" lineHeight="114.28571428571428%" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>New</Text>
        </Frame>
      </Frame>
      <Frame name="cell1_2" flex="row" w={240} gap={8} items="center" p={12}>
        <Text name="text1_2" color={mode["--foreground"]} font="Geist" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-secondary") }}>Aurora Scout</Text>
      </Frame>
      <Frame name="cell1_3" flex="row" w={800} grow={1} gap={8} items="center" p={12}>
        <Text name="text1_3" color={mode["--foreground"]} font="Geist" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-secondary") }}>Lightweight rover ideal for high-speed reconnaissance.</Text>
      </Frame>
      <Frame name="cell1_4" flex="row" w={240} gap={8} items="center" p={12}>
        <Text name="text1_4" color={mode["--foreground"]} font="Geist" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-secondary") }}>Sol 543</Text>
      </Frame>
    </Frame>
    <Frame name="row2" flex="row" w="fill" items="center" stroke={mode["--border"]} strokeWeights={{ top: 0, right: 0, bottom: 1, left: 0 }}>
      <Frame name="cell2_1" flex="row" w={160} gap={8} items="center" p={12}>
        <Frame name="label2" flex="row" gap={4} justify="center" items="center" p={8} bg={mode["--color-warning"]} rounded={mode["--radius-pill"]}>
          <Frame name="icon-Star-2" w={16} h={16} fills={[solid("#FFFFFF", { visible: false })]} overflow="hidden" visible={false}>
            <Vector name="Vector 2134" x={1.8756510019302368} y={1.89599609375} w={12.25} h={12.250665664672852} stroke={mode["--color-warning-foreground"]} strokeAlign="center" paths={[
              {
                windingRule: "NONZERO",
                data: "M6.124666666666667 0L4.251333333333333 4.250666319000549L0 6.124666165724286L4.251333333333333 7.998666012448023L6.124666666666667 12.250665664672852L7.9993333333333325 7.999332679060163L12.25 6.125332832336427L7.9993333333333325 4.25133298561269L6.124666666666667 0Z"
              }
            ]} />
          </Frame>
          <Text name="Text" color={mode["--color-warning-foreground"]} font="JetBrains Mono" lineHeight="114.28571428571428%" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>Active</Text>
        </Frame>
      </Frame>
      <Frame name="cell2_2" flex="row" w={240} gap={8} items="center" p={12}>
        <Text name="text2_2" color={mode["--foreground"]} font="JetBrains Mono" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>Curiosity-X</Text>
      </Frame>
      <Frame name="cell2_3" flex="row" w={800} grow={1} gap={8} items="center" p={12}>
        <Text name="text2_3" color={mode["--foreground"]} font="JetBrains Mono" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>Reliable all-rounder for exploration and sample collection.</Text>
      </Frame>
      <Frame name="cell2_4" flex="row" w={240} gap={8} items="center" p={12}>
        <Text name="text2_4" color={mode["--foreground"]} font="JetBrains Mono" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>Sol 527</Text>
      </Frame>
    </Frame>
    <Frame name="row3" flex="row" w="fill" items="center" stroke={mode["--border"]} strokeWeights={{ top: 0, right: 0, bottom: 1, left: 0 }}>
      <Frame name="cell3_1" flex="row" w={160} gap={8} items="center" p={12}>
        <Frame name="label3" flex="row" gap={4} justify="center" items="center" p={8} bg={mode["--color-warning"]} rounded={mode["--radius-pill"]}>
          <Frame name="icon-Star-2" w={16} h={16} fills={[solid("#FFFFFF", { visible: false })]} overflow="hidden" visible={false}>
            <Vector name="Vector 2134" x={1.8756510019302368} y={1.89599609375} w={12.25} h={12.250665664672852} stroke={mode["--color-warning-foreground"]} strokeAlign="center" paths={[
              {
                windingRule: "NONZERO",
                data: "M6.124666666666667 0L4.251333333333333 4.250666319000549L0 6.124666165724286L4.251333333333333 7.998666012448023L6.124666666666667 12.250665664672852L7.9993333333333325 7.999332679060163L12.25 6.125332832336427L7.9993333333333325 4.25133298561269L6.124666666666667 0Z"
              }
            ]} />
          </Frame>
          <Text name="Text" color={mode["--color-warning-foreground"]} font="JetBrains Mono" lineHeight="114.28571428571428%" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>Active</Text>
        </Frame>
      </Frame>
      <Frame name="cell3_2" flex="row" w={240} gap={8} items="center" p={12}>
        <Text name="text3_2" color={mode["--foreground"]} font="JetBrains Mono" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>Pathfinder Neo</Text>
      </Frame>
      <Frame name="cell3_3" flex="row" w={800} grow={1} gap={8} items="center" p={12}>
        <Text name="text3_3" color={mode["--foreground"]} font="JetBrains Mono" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>Compact model for short-range geological missions.</Text>
      </Frame>
      <Frame name="cell3_4" flex="row" w={240} gap={8} items="center" p={12}>
        <Text name="text3_4" color={mode["--foreground"]} font="JetBrains Mono" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>Sol 519</Text>
      </Frame>
    </Frame>
    <Frame name="row4" flex="row" w="fill" items="center" stroke={mode["--border"]} strokeWeights={{ top: 0, right: 0, bottom: 1, left: 0 }}>
      <Frame name="cell4_1" flex="row" w={160} gap={8} items="center" p={12}>
        <Frame name="label4" flex="row" gap={4} justify="center" items="center" p={8} bg={mode["--secondary"]} rounded={mode["--radius-pill"]}>
          <Frame name="icon-Star-2" w={16} h={16} fills={[solid("#FFFFFF", { visible: false })]} overflow="hidden" visible={false}>
            <Vector name="Vector 2134" x={1.8756510019302368} y={1.89599609375} w={12.25} h={12.250665664672852} stroke={mode["--secondary-foreground"]} strokeAlign="center" paths={[
              {
                windingRule: "NONZERO",
                data: "M6.124666666666667 0L4.251333333333333 4.250666319000549L0 6.124666165724286L4.251333333333333 7.998666012448023L6.124666666666667 12.250665664672852L7.9993333333333325 7.999332679060163L12.25 6.125332832336427L7.9993333333333325 4.25133298561269L6.124666666666667 0Z"
              }
            ]} />
          </Frame>
          <Text name="Text" color={mode["--secondary-foreground"]} font="JetBrains Mono" lineHeight="114.28571428571428%" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>Maintenance</Text>
        </Frame>
      </Frame>
      <Frame name="cell4_2" flex="row" w={240} gap={8} items="center" p={12}>
        <Text name="text4_2" color={mode["--foreground"]} font="JetBrains Mono" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>Spirit-9</Text>
      </Frame>
      <Frame name="cell4_3" flex="row" w={800} grow={1} gap={8} items="center" p={12}>
        <Text name="text4_3" color={mode["--foreground"]} font="JetBrains Mono" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>Completed mapping of Sector D-12 successfully.</Text>
      </Frame>
      <Frame name="cell4_4" flex="row" w={240} gap={8} items="center" p={12}>
        <Text name="text4_4" color={mode["--foreground"]} font="JetBrains Mono" fontOpticalSizing="none" bind={{ fontFamily: designVar("--font-primary") }}>—</Text>
      </Frame>
    </Frame>
  </Frame>
</Frame>