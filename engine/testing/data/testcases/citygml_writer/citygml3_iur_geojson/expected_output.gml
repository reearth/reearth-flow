<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:core="http://www.opengis.net/citygml/3.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:bldg="http://www.opengis.net/citygml/building/3.0" xmlns:tran="http://www.opengis.net/citygml/transportation/3.0" xmlns:brid="http://www.opengis.net/citygml/bridge/3.0" xmlns:tun="http://www.opengis.net/citygml/tunnel/3.0" xmlns:wtr="http://www.opengis.net/citygml/waterbody/3.0" xmlns:luse="http://www.opengis.net/citygml/landuse/3.0" xmlns:veg="http://www.opengis.net/citygml/vegetation/3.0" xmlns:frn="http://www.opengis.net/citygml/cityfurniture/3.0" xmlns:dem="http://www.opengis.net/citygml/relief/3.0" xmlns:gen="http://www.opengis.net/citygml/generics/3.0" xmlns:app="http://www.opengis.net/citygml/appearance/3.0" xmlns:con="http://www.opengis.net/citygml/construction/3.0" xmlns:grp="http://www.opengis.net/citygml/cityobjectgroup/3.0" xmlns:dyn="http://www.opengis.net/citygml/dynamizer/3.0" xmlns:vers="http://www.opengis.net/citygml/versioning/3.0" xmlns:pcl="http://www.opengis.net/citygml/pointcloud/3.0" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmlns:uro="https://www.geospatial.jp/iur/uro/4.0" xmlns:urc="https://www.geospatial.jp/iur/urc/4.0" xsi:schemaLocation="http://www.opengis.net/gml/3.2 http://schemas.opengis.net/gml/3.2.1/gml.xsd http://www.opengis.net/citygml/3.0 http://schemas.opengis.net/citygml/3.0/core.xsd http://www.opengis.net/citygml/building/3.0 http://schemas.opengis.net/citygml/building/3.0/building.xsd http://www.opengis.net/citygml/transportation/3.0 http://schemas.opengis.net/citygml/transportation/3.0/transportation.xsd http://www.opengis.net/citygml/bridge/3.0 http://schemas.opengis.net/citygml/bridge/3.0/bridge.xsd http://www.opengis.net/citygml/tunnel/3.0 http://schemas.opengis.net/citygml/tunnel/3.0/tunnel.xsd http://www.opengis.net/citygml/waterbody/3.0 http://schemas.opengis.net/citygml/waterbody/3.0/waterBody.xsd http://www.opengis.net/citygml/landuse/3.0 http://schemas.opengis.net/citygml/landuse/3.0/landUse.xsd http://www.opengis.net/citygml/vegetation/3.0 http://schemas.opengis.net/citygml/vegetation/3.0/vegetation.xsd http://www.opengis.net/citygml/cityfurniture/3.0 http://schemas.opengis.net/citygml/cityfurniture/3.0/cityFurniture.xsd http://www.opengis.net/citygml/relief/3.0 http://schemas.opengis.net/citygml/relief/3.0/relief.xsd http://www.opengis.net/citygml/generics/3.0 http://schemas.opengis.net/citygml/generics/3.0/generics.xsd http://www.opengis.net/citygml/appearance/3.0 http://schemas.opengis.net/citygml/appearance/3.0/appearance.xsd http://www.opengis.net/citygml/construction/3.0 http://schemas.opengis.net/citygml/construction/3.0/construction.xsd http://www.opengis.net/citygml/cityobjectgroup/3.0 http://schemas.opengis.net/citygml/cityobjectgroup/3.0/cityObjectGroup.xsd https://www.geospatial.jp/iur/uro/4.0 https://www.geospatial.jp/iur/schemas/uro/4.0/urbanObject.xsd https://www.geospatial.jp/iur/urc/4.0 https://www.geospatial.jp/iur/schemas/urc/4.0/urbanCore.xsd">
  <gml:boundedBy>
    <gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/4979" srsDimension="3">
      <gml:lowerCorner>35.6 139.7 10</gml:lowerCorner>
      <gml:upperCorner>35.61 139.73 12</gml:upperCorner>
    </gml:Envelope>
  </gml:boundedBy>
  <core:cityObjectMember>
    <bldg:Building gml:id="bldg_iur_geojson_1">
      <core:adeOfAbstractCityObject>
        <urc:KeyValuePairAttribute>
          <urc:key>management</urc:key>
          <urc:stringValue>test only</urc:stringValue>
        </urc:KeyValuePairAttribute>
      </core:adeOfAbstractCityObject>
      <core:lod0MultiSurface>
        <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/4979" srsDimension="3">
          <gml:surfaceMember>
            <gml:Polygon>
              <gml:exterior>
                <gml:LinearRing>
                  <gml:posList>35.6 139.7 10 35.6 139.71 10 35.61 139.71 12 35.61 139.7 12 35.6 139.7 10</gml:posList>
                </gml:LinearRing>
              </gml:exterior>
            </gml:Polygon>
          </gml:surfaceMember>
        </gml:MultiSurface>
      </core:lod0MultiSurface>
      <con:adeOfAbstractConstruction>
        <uro:ConstructionBaseAttribute>
          <uro:administrator>test administrator</uro:administrator>
        </uro:ConstructionBaseAttribute>
      </con:adeOfAbstractConstruction>
      <bldg:adeOfAbstractBuilding>
        <uro:BuildingIDAttribute>
          <uro:buildingID>13101-bldg-0001</uro:buildingID>
          <uro:city>13101</uro:city>
        </uro:BuildingIDAttribute>
      </bldg:adeOfAbstractBuilding>
      <bldg:adeOfAbstractBuilding>
        <uro:BuildingDetailAttribute>
          <uro:implementingBody>test body</uro:implementingBody>
          <uro:note>main block</uro:note>
          <uro:surveyYear>2024-04-01</uro:surveyYear>
        </uro:BuildingDetailAttribute>
      </bldg:adeOfAbstractBuilding>
      <bldg:adeOfAbstractBuilding>
        <uro:BuildingDetailAttribute>
          <uro:reference>test reference</uro:reference>
          <uro:note>annex</uro:note>
          <uro:surveyYear>2023-04-01</uro:surveyYear>
        </uro:BuildingDetailAttribute>
      </bldg:adeOfAbstractBuilding>
    </bldg:Building>
  </core:cityObjectMember>
  <core:cityObjectMember>
    <uro:UndergroundBuilding gml:id="ub_iur_geojson_1">
      <core:lod0MultiSurface>
        <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/4979" srsDimension="3">
          <gml:surfaceMember>
            <gml:Polygon>
              <gml:exterior>
                <gml:LinearRing>
                  <gml:posList>35.6 139.72 10 35.6 139.73 10 35.61 139.73 12 35.61 139.72 12 35.6 139.72 10</gml:posList>
                </gml:LinearRing>
              </gml:exterior>
            </gml:Polygon>
          </gml:surfaceMember>
        </gml:MultiSurface>
      </core:lod0MultiSurface>
      <bldg:adeOfAbstractBuilding>
        <uro:BuildingIDAttribute>
          <uro:buildingID>13101-ub-0001</uro:buildingID>
          <uro:city>13101</uro:city>
        </uro:BuildingIDAttribute>
      </bldg:adeOfAbstractBuilding>
    </uro:UndergroundBuilding>
  </core:cityObjectMember>
</core:CityModel>