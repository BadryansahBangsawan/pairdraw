<Shape x={40} y={40} kind="ellipse" w={140} h={70} truncate bg="#D5E8D4" stroke="#82B366" strokeAlign="center">Order placed</Shape>

<Shape x={260} y={25} kind="diamond" w={120} h={100} truncate bg="#FFF2CC" stroke="#D6B656" strokeAlign="center">In stock?</Shape>

<Shape x={460} y={45} kind="rounded_rectangle" w={140} h={60} truncate bg="#DAE8FC" stroke="#6C8EBF" strokeAlign="center" rounded={24}>Ship order</Shape>

<Shape x={280} y={220} kind="eng_database" w={80} h={100} truncate bg="#E1D5E7" stroke="#9673A6" strokeAlign="center">Inventory</Shape>

<Shape x={460} y={220} kind="document_single" w={140} h={80} truncate bg="#F8CECC" stroke="#B85450" strokeAlign="center">Back-order</Shape>

<Text name="Checked nightly" x={40} y={250} w={160} h={30} color="#666666" size={12} italic textAlignVertical="center" textAutoResize="none">Checked nightly</Text>

<Connector from="Order placed" to="In stock?" endCap="arrow_equilateral" stroke="#000000" strokeWidth={1} />

<Connector from="In stock?" to="Ship order" endCap="arrow_equilateral" stroke="#000000" strokeWidth={1}>yes</Connector>

<Connector from="In stock?" to="Back-order" fromSide="right" toSide="top" endCap="arrow_equilateral" stroke="#000000" strokeWidth={1}>no</Connector>

<Connector from="In stock?" to="Inventory" line="straight" endCap="none" stroke="#000000" strokeWidth={1} dashPattern={[3, 3]} />

<Connector from="Back-order" to="Ship order" fromSide="top" toSide="bottom" line="curved" stroke="#B85450" strokeWidth={1} />