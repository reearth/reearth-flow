<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:core="http://www.opengis.net/citygml/3.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:bldg="http://www.opengis.net/citygml/building/3.0" xmlns:con="http://www.opengis.net/citygml/construction/3.0" xmlns:grp="http://www.opengis.net/citygml/cityobjectgroup/3.0" xmlns:xlink="http://www.w3.org/1999/xlink">
<gml:boundedBy><gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
<gml:lowerCorner>35.700000 139.800000 0</gml:lowerCorner><gml:upperCorner>35.701000 139.801000 3</gml:upperCorner>
</gml:Envelope></gml:boundedBy>

<core:cityObjectMember>
<bldg:Building gml:id="B1">
<gml:name>building with grouped rooms</gml:name>
<bldg:buildingRoom><bldg:BuildingRoom gml:id="R1">
<gml:name>room 1</gml:name>
<core:boundary><con:FloorSurface gml:id="FS1"><core:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>35.700100 139.800100 0 35.700100 139.800500 0 35.700500 139.800500 0 35.700500 139.800100 0 35.700100 139.800100 0</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></core:lod2MultiSurface></con:FloorSurface></core:boundary>
</bldg:BuildingRoom></bldg:buildingRoom>
<bldg:buildingRoom><bldg:BuildingRoom gml:id="R2">
<gml:name>room 2</gml:name>
</bldg:BuildingRoom></bldg:buildingRoom>
</bldg:Building>
</core:cityObjectMember>

<core:cityObjectMember>
<grp:CityObjectGroup gml:id="G1">
<gml:name>office rooms</gml:name>
<grp:groupMember><grp:Role><grp:role>office</grp:role><grp:groupMember xlink:href="#R1"/></grp:Role></grp:groupMember>
<grp:groupMember><grp:Role><grp:groupMember xlink:href="#R2"/></grp:Role></grp:groupMember>
<grp:parent xlink:href="#B1"/>
</grp:CityObjectGroup>
</core:cityObjectMember>

</core:CityModel>
