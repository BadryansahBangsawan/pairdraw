<Shape y={24} w={96} h={56} bg="#FFFFFF" stroke="#757575" strokeWidth={4} strokeAlign="center">Start</Shape>

<Shape x={156} y={20} kind="diamond" w={128} h={56} bg="#FFFFFF" stroke="#757575" strokeWidth={4} strokeAlign="center">Ready?</Shape>

<Shape x={448} kind="eng_database" w={96} h={56} bg="#FFFFFF" stroke="#757575" strokeWidth={4} strokeAlign="center">Store</Shape>

<Shape x={448} y={144} w={96} h={56} bg="#FFFFFF" stroke="#757575" strokeWidth={4} strokeAlign="center">Stop</Shape>

<Connector from="Start" to="Ready?" fromSide="right" toSide="left" endCap="arrow_equilateral" />

<Connector from="Ready?" to="Store" fromSide="right" toSide="left" endCap="arrow_equilateral">yes</Connector>

<Connector from="Ready?" to="Stop" fromSide="right" toSide="left" endCap="arrow_equilateral">no</Connector>