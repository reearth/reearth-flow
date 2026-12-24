<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:core="http://www.opengis.net/citygml/3.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:bldg="http://www.opengis.net/citygml/building/3.0" xmlns:tran="http://www.opengis.net/citygml/transportation/3.0" xmlns:brid="http://www.opengis.net/citygml/bridge/3.0" xmlns:tun="http://www.opengis.net/citygml/tunnel/3.0" xmlns:wtr="http://www.opengis.net/citygml/waterbody/3.0" xmlns:luse="http://www.opengis.net/citygml/landuse/3.0" xmlns:veg="http://www.opengis.net/citygml/vegetation/3.0" xmlns:frn="http://www.opengis.net/citygml/cityfurniture/3.0" xmlns:dem="http://www.opengis.net/citygml/relief/3.0" xmlns:gen="http://www.opengis.net/citygml/generics/3.0" xmlns:app="http://www.opengis.net/citygml/appearance/3.0" xmlns:con="http://www.opengis.net/citygml/construction/3.0" xmlns:grp="http://www.opengis.net/citygml/cityobjectgroup/3.0" xmlns:dyn="http://www.opengis.net/citygml/dynamizer/3.0" xmlns:vers="http://www.opengis.net/citygml/versioning/3.0" xmlns:pcl="http://www.opengis.net/citygml/pointcloud/3.0" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://www.opengis.net/gml/3.2 http://schemas.opengis.net/gml/3.2.1/gml.xsd http://www.opengis.net/citygml/3.0 http://schemas.opengis.net/citygml/3.0/core.xsd http://www.opengis.net/citygml/building/3.0 http://schemas.opengis.net/citygml/building/3.0/building.xsd http://www.opengis.net/citygml/transportation/3.0 http://schemas.opengis.net/citygml/transportation/3.0/transportation.xsd http://www.opengis.net/citygml/bridge/3.0 http://schemas.opengis.net/citygml/bridge/3.0/bridge.xsd http://www.opengis.net/citygml/tunnel/3.0 http://schemas.opengis.net/citygml/tunnel/3.0/tunnel.xsd http://www.opengis.net/citygml/waterbody/3.0 http://schemas.opengis.net/citygml/waterbody/3.0/waterBody.xsd http://www.opengis.net/citygml/landuse/3.0 http://schemas.opengis.net/citygml/landuse/3.0/landUse.xsd http://www.opengis.net/citygml/vegetation/3.0 http://schemas.opengis.net/citygml/vegetation/3.0/vegetation.xsd http://www.opengis.net/citygml/cityfurniture/3.0 http://schemas.opengis.net/citygml/cityfurniture/3.0/cityFurniture.xsd http://www.opengis.net/citygml/relief/3.0 http://schemas.opengis.net/citygml/relief/3.0/relief.xsd http://www.opengis.net/citygml/generics/3.0 http://schemas.opengis.net/citygml/generics/3.0/generics.xsd http://www.opengis.net/citygml/appearance/3.0 http://schemas.opengis.net/citygml/appearance/3.0/appearance.xsd http://www.opengis.net/citygml/construction/3.0 http://schemas.opengis.net/citygml/construction/3.0/construction.xsd http://www.opengis.net/citygml/cityobjectgroup/3.0 http://schemas.opengis.net/citygml/cityobjectgroup/3.0/cityObjectGroup.xsd">
  <gml:boundedBy>
    <gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
      <gml:lowerCorner>35.6998 139.8 0</gml:lowerCorner>
      <gml:upperCorner>35.701 139.8014 10</gml:upperCorner>
    </gml:Envelope>
  </gml:boundedBy>
  <core:cityObjectMember>
    <bldg:Building gml:id="B1">
      <gml:name>hierarchy building</gml:name>
      <core:boundary>
        <con:WallSurface gml:id="WS_S">
          <core:lod2MultiSurface>
            <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
              <gml:surfaceMember>
                <gml:Polygon gml:id="poly_1">
                  <gml:exterior>
                    <gml:LinearRing>
                      <gml:posList>35.7 139.8 0 35.7 139.801 0 35.7 139.801 10 35.7 139.8 10 35.7 139.8 0</gml:posList>
                    </gml:LinearRing>
                  </gml:exterior>
                </gml:Polygon>
              </gml:surfaceMember>
            </gml:MultiSurface>
          </core:lod2MultiSurface>
          <con:fillingSurface>
            <con:WindowSurface gml:id="WIN1">
              <core:lod3MultiSurface>
                <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
                  <gml:surfaceMember>
                    <gml:Polygon>
                      <gml:exterior>
                        <gml:LinearRing>
                          <gml:posList>35.7 139.8002 2 35.7 139.8004 2 35.7 139.8004 4 35.7 139.8002 4 35.7 139.8002 2</gml:posList>
                        </gml:LinearRing>
                      </gml:exterior>
                    </gml:Polygon>
                  </gml:surfaceMember>
                </gml:MultiSurface>
              </core:lod3MultiSurface>
            </con:WindowSurface>
          </con:fillingSurface>
          <con:fillingSurface>
            <con:DoorSurface gml:id="DOOR1">
              <core:lod3MultiSurface>
                <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
                  <gml:surfaceMember>
                    <gml:Polygon>
                      <gml:exterior>
                        <gml:LinearRing>
                          <gml:posList>35.7 139.8006 0 35.7 139.8008 0 35.7 139.8008 2 35.7 139.8006 2 35.7 139.8006 0</gml:posList>
                        </gml:LinearRing>
                      </gml:exterior>
                    </gml:Polygon>
                  </gml:surfaceMember>
                </gml:MultiSurface>
              </core:lod3MultiSurface>
            </con:DoorSurface>
          </con:fillingSurface>
        </con:WallSurface>
      </core:boundary>
      <core:boundary>
        <con:WallSurface gml:id="WS_E">
          <core:lod2MultiSurface>
            <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
              <gml:surfaceMember>
                <gml:Polygon gml:id="poly_2">
                  <gml:exterior>
                    <gml:LinearRing>
                      <gml:posList>35.7 139.801 0 35.701 139.801 0 35.701 139.801 10 35.7 139.801 10 35.7 139.801 0</gml:posList>
                    </gml:LinearRing>
                  </gml:exterior>
                </gml:Polygon>
              </gml:surfaceMember>
            </gml:MultiSurface>
          </core:lod2MultiSurface>
        </con:WallSurface>
      </core:boundary>
      <core:boundary>
        <con:WallSurface gml:id="WS_N">
          <core:lod2MultiSurface>
            <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
              <gml:surfaceMember>
                <gml:Polygon gml:id="poly_3">
                  <gml:exterior>
                    <gml:LinearRing>
                      <gml:posList>35.701 139.801 0 35.701 139.8 0 35.701 139.8 10 35.701 139.801 10 35.701 139.801 0</gml:posList>
                    </gml:LinearRing>
                  </gml:exterior>
                </gml:Polygon>
              </gml:surfaceMember>
            </gml:MultiSurface>
          </core:lod2MultiSurface>
        </con:WallSurface>
      </core:boundary>
      <core:boundary>
        <con:WallSurface gml:id="WS_W">
          <core:lod2MultiSurface>
            <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
              <gml:surfaceMember>
                <gml:Polygon gml:id="poly_4">
                  <gml:exterior>
                    <gml:LinearRing>
                      <gml:posList>35.701 139.8 0 35.7 139.8 0 35.7 139.8 10 35.701 139.8 10 35.701 139.8 0</gml:posList>
                    </gml:LinearRing>
                  </gml:exterior>
                </gml:Polygon>
              </gml:surfaceMember>
            </gml:MultiSurface>
          </core:lod2MultiSurface>
        </con:WallSurface>
      </core:boundary>
      <core:boundary>
        <con:RoofSurface gml:id="RS1">
          <core:lod2MultiSurface>
            <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
              <gml:surfaceMember>
                <gml:Polygon gml:id="poly_5">
                  <gml:exterior>
                    <gml:LinearRing>
                      <gml:posList>35.7 139.8 10 35.7 139.801 10 35.701 139.801 10 35.701 139.8 10 35.7 139.8 10</gml:posList>
                    </gml:LinearRing>
                  </gml:exterior>
                </gml:Polygon>
              </gml:surfaceMember>
            </gml:MultiSurface>
          </core:lod2MultiSurface>
        </con:RoofSurface>
      </core:boundary>
      <core:boundary>
        <con:GroundSurface gml:id="GS1">
          <core:lod2MultiSurface>
            <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
              <gml:surfaceMember>
                <gml:Polygon gml:id="poly_6">
                  <gml:exterior>
                    <gml:LinearRing>
                      <gml:posList>35.7 139.8 0 35.701 139.8 0 35.701 139.801 0 35.7 139.801 0 35.7 139.8 0</gml:posList>
                    </gml:LinearRing>
                  </gml:exterior>
                </gml:Polygon>
              </gml:surfaceMember>
            </gml:MultiSurface>
          </core:lod2MultiSurface>
        </con:GroundSurface>
      </core:boundary>
      <core:boundary>
        <con:OuterCeilingSurface gml:id="OCS1">
          <core:lod2MultiSurface>
            <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
              <gml:surfaceMember>
                <gml:Polygon>
                  <gml:exterior>
                    <gml:LinearRing>
                      <gml:posList>35.7 139.8 3 35.6998 139.8 3 35.6998 139.8004 3 35.7 139.8004 3 35.7 139.8 3</gml:posList>
                    </gml:LinearRing>
                  </gml:exterior>
                </gml:Polygon>
              </gml:surfaceMember>
            </gml:MultiSurface>
          </core:lod2MultiSurface>
        </con:OuterCeilingSurface>
      </core:boundary>
      <core:lod2Solid>
        <gml:Solid srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
          <gml:exterior>
            <gml:Shell>
              <gml:surfaceMember xlink:href="#poly_1"/>
              <gml:surfaceMember xlink:href="#poly_2"/>
              <gml:surfaceMember xlink:href="#poly_3"/>
              <gml:surfaceMember xlink:href="#poly_4"/>
              <gml:surfaceMember xlink:href="#poly_5"/>
              <gml:surfaceMember xlink:href="#poly_6"/>
            </gml:Shell>
          </gml:exterior>
        </gml:Solid>
      </core:lod2Solid>
      <bldg:buildingRoom>
        <bldg:BuildingRoom gml:id="R1">
          <gml:name>room 1</gml:name>
          <core:boundary>
            <con:InteriorWallSurface gml:id="IWS1">
              <core:lod2MultiSurface>
                <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
                  <gml:surfaceMember>
                    <gml:Polygon>
                      <gml:exterior>
                        <gml:LinearRing>
                          <gml:posList>35.7001 139.8001 0 35.7001 139.8001 3 35.7001 139.8005 3 35.7001 139.8005 0 35.7001 139.8001 0</gml:posList>
                        </gml:LinearRing>
                      </gml:exterior>
                    </gml:Polygon>
                  </gml:surfaceMember>
                </gml:MultiSurface>
              </core:lod2MultiSurface>
            </con:InteriorWallSurface>
          </core:boundary>
          <core:boundary>
            <con:FloorSurface gml:id="FS1">
              <core:lod2MultiSurface>
                <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
                  <gml:surfaceMember>
                    <gml:Polygon>
                      <gml:exterior>
                        <gml:LinearRing>
                          <gml:posList>35.7001 139.8001 0 35.7001 139.8005 0 35.7005 139.8005 0 35.7005 139.8001 0 35.7001 139.8001 0</gml:posList>
                        </gml:LinearRing>
                      </gml:exterior>
                    </gml:Polygon>
                  </gml:surfaceMember>
                </gml:MultiSurface>
              </core:lod2MultiSurface>
            </con:FloorSurface>
          </core:boundary>
          <core:boundary>
            <con:CeilingSurface gml:id="CS1">
              <core:lod2MultiSurface>
                <gml:MultiSurface srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
                  <gml:surfaceMember>
                    <gml:Polygon>
                      <gml:exterior>
                        <gml:LinearRing>
                          <gml:posList>35.7001 139.8001 3 35.7005 139.8001 3 35.7005 139.8005 3 35.7001 139.8005 3 35.7001 139.8001 3</gml:posList>
                        </gml:LinearRing>
                      </gml:exterior>
                    </gml:Polygon>
                  </gml:surfaceMember>
                </gml:MultiSurface>
              </core:lod2MultiSurface>
            </con:CeilingSurface>
          </core:boundary>
        </bldg:BuildingRoom>
      </bldg:buildingRoom>
      <bldg:buildingRoom>
        <bldg:BuildingRoom gml:id="R2">
          <gml:name>room 2 without geometry</gml:name>
        </bldg:BuildingRoom>
      </bldg:buildingRoom>
      <bldg:buildingSubdivision>
        <bldg:BuildingUnit gml:id="U1">
          <gml:name>unit 1</gml:name>
          <bldg:buildingRoom xlink:href="#R1"/>
        </bldg:BuildingUnit>
      </bldg:buildingSubdivision>
      <bldg:buildingSubdivision>
        <bldg:Storey gml:id="ST1">
          <gml:name>1F</gml:name>
          <bldg:buildingRoom xlink:href="#R2"/>
          <bldg:buildingUnit xlink:href="#U1"/>
        </bldg:Storey>
      </bldg:buildingSubdivision>
      <bldg:buildingPart>
        <bldg:BuildingPart gml:id="BP1">
          <core:lod1Solid>
            <gml:Solid srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
              <gml:exterior>
                <gml:Shell>
                  <gml:surfaceMember>
                    <gml:Polygon>
                      <gml:exterior>
                        <gml:LinearRing>
                          <gml:posList>35.7 139.801 0 35.7004 139.801 0 35.7004 139.8014 0 35.7 139.8014 0 35.7 139.801 0</gml:posList>
                        </gml:LinearRing>
                      </gml:exterior>
                    </gml:Polygon>
                  </gml:surfaceMember>
                  <gml:surfaceMember>
                    <gml:Polygon>
                      <gml:exterior>
                        <gml:LinearRing>
                          <gml:posList>35.7 139.801 5 35.7 139.8014 5 35.7004 139.8014 5 35.7004 139.801 5 35.7 139.801 5</gml:posList>
                        </gml:LinearRing>
                      </gml:exterior>
                    </gml:Polygon>
                  </gml:surfaceMember>
                  <gml:surfaceMember>
                    <gml:Polygon>
                      <gml:exterior>
                        <gml:LinearRing>
                          <gml:posList>35.7 139.801 0 35.7 139.8014 0 35.7 139.8014 5 35.7 139.801 5 35.7 139.801 0</gml:posList>
                        </gml:LinearRing>
                      </gml:exterior>
                    </gml:Polygon>
                  </gml:surfaceMember>
                  <gml:surfaceMember>
                    <gml:Polygon>
                      <gml:exterior>
                        <gml:LinearRing>
                          <gml:posList>35.7 139.8014 0 35.7004 139.8014 0 35.7004 139.8014 5 35.7 139.8014 5 35.7 139.8014 0</gml:posList>
                        </gml:LinearRing>
                      </gml:exterior>
                    </gml:Polygon>
                  </gml:surfaceMember>
                  <gml:surfaceMember>
                    <gml:Polygon>
                      <gml:exterior>
                        <gml:LinearRing>
                          <gml:posList>35.7004 139.8014 0 35.7004 139.801 0 35.7004 139.801 5 35.7004 139.8014 5 35.7004 139.8014 0</gml:posList>
                        </gml:LinearRing>
                      </gml:exterior>
                    </gml:Polygon>
                  </gml:surfaceMember>
                  <gml:surfaceMember>
                    <gml:Polygon>
                      <gml:exterior>
                        <gml:LinearRing>
                          <gml:posList>35.7004 139.801 0 35.7 139.801 0 35.7 139.801 5 35.7004 139.801 5 35.7004 139.801 0</gml:posList>
                        </gml:LinearRing>
                      </gml:exterior>
                    </gml:Polygon>
                  </gml:surfaceMember>
                </gml:Shell>
              </gml:exterior>
            </gml:Solid>
          </core:lod1Solid>
        </bldg:BuildingPart>
      </bldg:buildingPart>
    </bldg:Building>
  </core:cityObjectMember>
</core:CityModel>