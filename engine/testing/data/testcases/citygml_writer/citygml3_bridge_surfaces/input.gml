<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:core="http://www.opengis.net/citygml/3.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:bldg="http://www.opengis.net/citygml/building/3.0" xmlns:con="http://www.opengis.net/citygml/construction/3.0" xmlns:tran="http://www.opengis.net/citygml/transportation/3.0" xmlns:brid="http://www.opengis.net/citygml/bridge/3.0" xmlns:xlink="http://www.w3.org/1999/xlink">
<gml:boundedBy><gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
<gml:lowerCorner>35.700000 139.804000 4</gml:lowerCorner><gml:upperCorner>35.700400 139.805000 5</gml:upperCorner>
</gml:Envelope></gml:boundedBy>

<core:cityObjectMember>
<brid:Bridge gml:id="BR1">
<gml:name>surface bridge</gml:name>
<core:boundary><con:OuterFloorSurface gml:id="OFS1"><core:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>35.700000 139.804000 5 35.700000 139.805000 5 35.700400 139.805000 5 35.700400 139.804000 5 35.700000 139.804000 5</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></core:lod2MultiSurface></con:OuterFloorSurface></core:boundary>
<core:boundary><con:OuterCeilingSurface gml:id="OCS2"><core:lod2MultiSurface><gml:MultiSurface><gml:surfaceMember><gml:Polygon><gml:exterior><gml:LinearRing><gml:posList>35.700000 139.804000 4 35.700400 139.804000 4 35.700400 139.805000 4 35.700000 139.805000 4 35.700000 139.804000 4</gml:posList></gml:LinearRing></gml:exterior></gml:Polygon></gml:surfaceMember></gml:MultiSurface></core:lod2MultiSurface></con:OuterCeilingSurface></core:boundary>
</brid:Bridge>
</core:cityObjectMember>

</core:CityModel>
