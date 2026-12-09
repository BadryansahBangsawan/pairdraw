<Component name="C" w={200} h={40} fills={[solid("#FFFFFF", { visible: false })]}>
  <Text name="Label" color="#000000" size={12} fontFeatures={{ liga: true, calt: true }} bind={{ text: designVar("Label") }}>VAR</Text>
</Component>

<Component name="W" x={300} w={220} h={60} fills={[solid("#FFFFFF", { visible: false })]}>
  <Frame name="C" w={200} h={40} fills={[solid("#FFFFFF", { visible: false })]}>
    <Text name="Label" color="#000000" size={12} fontFeatures={{ liga: true, calt: true }}>INNER</Text>
  </Frame>
</Component>

<Frame name="direct" y={120} w={200} h={40} fills={[solid("#FFFFFF", { visible: false })]}>
  <Text name="Label" color="#000000" size={12} fontFeatures={{ liga: true, calt: true }}>INNER</Text>
</Frame>

<Frame name="placed" x={300} y={120} w={220} h={60} fills={[solid("#FFFFFF", { visible: false })]}>
  <Frame name="C" w={200} h={40} fills={[solid("#FFFFFF", { visible: false })]}>
    <Text name="Label" color="#000000" size={12} fontFeatures={{ liga: true, calt: true }}>OUTER</Text>
  </Frame>
</Frame>