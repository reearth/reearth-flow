<?xml version="1.0" encoding="UTF-8"?>
<core:CityModel xmlns:core="http://www.opengis.net/citygml/3.0" xmlns:gml="http://www.opengis.net/gml/3.2" xmlns:bldg="http://www.opengis.net/citygml/building/3.0" xmlns:tran="http://www.opengis.net/citygml/transportation/3.0" xmlns:brid="http://www.opengis.net/citygml/bridge/3.0" xmlns:tun="http://www.opengis.net/citygml/tunnel/3.0" xmlns:wtr="http://www.opengis.net/citygml/waterbody/3.0" xmlns:luse="http://www.opengis.net/citygml/landuse/3.0" xmlns:veg="http://www.opengis.net/citygml/vegetation/3.0" xmlns:frn="http://www.opengis.net/citygml/cityfurniture/3.0" xmlns:dem="http://www.opengis.net/citygml/relief/3.0" xmlns:gen="http://www.opengis.net/citygml/generics/3.0" xmlns:app="http://www.opengis.net/citygml/appearance/3.0" xmlns:con="http://www.opengis.net/citygml/construction/3.0" xmlns:grp="http://www.opengis.net/citygml/cityobjectgroup/3.0" xmlns:dyn="http://www.opengis.net/citygml/dynamizer/3.0" xmlns:vers="http://www.opengis.net/citygml/versioning/3.0" xmlns:pcl="http://www.opengis.net/citygml/pointcloud/3.0" xmlns:xlink="http://www.w3.org/1999/xlink" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xsi:schemaLocation="http://www.opengis.net/gml/3.2 http://schemas.opengis.net/gml/3.2.1/gml.xsd http://www.opengis.net/citygml/3.0 http://schemas.opengis.net/citygml/3.0/core.xsd http://www.opengis.net/citygml/building/3.0 http://schemas.opengis.net/citygml/building/3.0/building.xsd http://www.opengis.net/citygml/transportation/3.0 http://schemas.opengis.net/citygml/transportation/3.0/transportation.xsd http://www.opengis.net/citygml/bridge/3.0 http://schemas.opengis.net/citygml/bridge/3.0/bridge.xsd http://www.opengis.net/citygml/tunnel/3.0 http://schemas.opengis.net/citygml/tunnel/3.0/tunnel.xsd http://www.opengis.net/citygml/waterbody/3.0 http://schemas.opengis.net/citygml/waterbody/3.0/waterBody.xsd http://www.opengis.net/citygml/landuse/3.0 http://schemas.opengis.net/citygml/landuse/3.0/landUse.xsd http://www.opengis.net/citygml/vegetation/3.0 http://schemas.opengis.net/citygml/vegetation/3.0/vegetation.xsd http://www.opengis.net/citygml/cityfurniture/3.0 http://schemas.opengis.net/citygml/cityfurniture/3.0/cityFurniture.xsd http://www.opengis.net/citygml/relief/3.0 http://schemas.opengis.net/citygml/relief/3.0/relief.xsd http://www.opengis.net/citygml/generics/3.0 http://schemas.opengis.net/citygml/generics/3.0/generics.xsd http://www.opengis.net/citygml/appearance/3.0 http://schemas.opengis.net/citygml/appearance/3.0/appearance.xsd http://www.opengis.net/citygml/construction/3.0 http://schemas.opengis.net/citygml/construction/3.0/construction.xsd http://www.opengis.net/citygml/cityobjectgroup/3.0 http://schemas.opengis.net/citygml/cityobjectgroup/3.0/cityObjectGroup.xsd">
  <gml:boundedBy>
    <gml:Envelope srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
      <gml:lowerCorner>35.7 139.8 0</gml:lowerCorner>
      <gml:upperCorner>35.701 139.801 12</gml:upperCorner>
    </gml:Envelope>
  </gml:boundedBy>
  <core:cityObjectMember>
    <bldg:Building gml:id="bldg_attr_1">
      <core:creationDate>2025-06-01T09:30:00+09:00</core:creationDate>
      <core:validFrom>2025-07-01T00:00:00+09:00</core:validFrom>
      <core:externalReference>
        <core:ExternalReference>
          <core:targetResource>https://example.com/registry/buildings/A-0042</core:targetResource>
          <core:informationSystem>https://example.com/registry</core:informationSystem>
          <core:relationType>http://www.w3.org/2002/07/owl#sameAs</core:relationType>
        </core:ExternalReference>
      </core:externalReference>
      <core:genericAttribute>
        <gen:StringAttribute>
          <gen:name>管理番号</gen:name>
          <gen:value>A-0042</gen:value>
        </gen:StringAttribute>
      </core:genericAttribute>
      <core:genericAttribute>
        <gen:IntAttribute>
          <gen:name>改修回数</gen:name>
          <gen:value>2</gen:value>
        </gen:IntAttribute>
      </core:genericAttribute>
      <core:genericAttribute>
        <gen:DoubleAttribute>
          <gen:name>容積充足率</gen:name>
          <gen:value>0.75</gen:value>
        </gen:DoubleAttribute>
      </core:genericAttribute>
      <core:genericAttribute>
        <gen:DateAttribute>
          <gen:name>調査日</gen:name>
          <gen:value>2025-04-01</gen:value>
        </gen:DateAttribute>
      </core:genericAttribute>
      <core:genericAttribute>
        <gen:UriAttribute>
          <gen:name>参照資料</gen:name>
          <gen:value>https://example.com/survey/A-0042</gen:value>
        </gen:UriAttribute>
      </core:genericAttribute>
      <core:genericAttribute>
        <gen:MeasureAttribute>
          <gen:name>敷地標高</gen:name>
          <gen:value uom="m">12.5</gen:value>
        </gen:MeasureAttribute>
      </core:genericAttribute>
      <core:genericAttribute>
        <gen:CodeAttribute>
          <gen:name>旧建物区分</gen:name>
          <gen:value codeSpace="expected_output_codelists/Building_class.xml">5002</gen:value>
        </gen:CodeAttribute>
      </core:genericAttribute>
      <core:genericAttribute>
        <gen:GenericAttributeSet>
          <gen:name>現地調査</gen:name>
          <gen:codeSpace>https://example.com/survey</gen:codeSpace>
          <gen:genericAttribute>
            <gen:StringAttribute>
              <gen:name>調査者</gen:name>
              <gen:value>試験班</gen:value>
            </gen:StringAttribute>
          </gen:genericAttribute>
          <gen:genericAttribute>
            <gen:IntAttribute>
              <gen:name>評点</gen:name>
              <gen:value>85</gen:value>
            </gen:IntAttribute>
          </gen:genericAttribute>
        </gen:GenericAttributeSet>
      </core:genericAttribute>
      <core:genericAttribute>
        <gen:MeasureAttribute>
          <gen:name>年間予測日射量</gen:name>
          <gen:value uom="kWh">1234.5</gen:value>
        </gen:MeasureAttribute>
      </core:genericAttribute>
      <core:spaceType>closed</core:spaceType>
      <core:lod1Solid>
        <gml:Solid srsName="http://www.opengis.net/def/crs/EPSG/0/6697" srsDimension="3">
          <gml:exterior>
            <gml:Shell>
              <gml:surfaceMember>
                <gml:Polygon>
                  <gml:exterior>
                    <gml:LinearRing>
                      <gml:posList>35.701 139.8 0 35.701 139.801 0 35.7 139.801 0 35.7 139.8 0 35.701 139.8 0</gml:posList>
                    </gml:LinearRing>
                  </gml:exterior>
                </gml:Polygon>
              </gml:surfaceMember>
              <gml:surfaceMember>
                <gml:Polygon>
                  <gml:exterior>
                    <gml:LinearRing>
                      <gml:posList>35.7 139.8 12 35.7 139.801 12 35.701 139.801 12 35.701 139.8 12 35.7 139.8 12</gml:posList>
                    </gml:LinearRing>
                  </gml:exterior>
                </gml:Polygon>
              </gml:surfaceMember>
              <gml:surfaceMember>
                <gml:Polygon>
                  <gml:exterior>
                    <gml:LinearRing>
                      <gml:posList>35.7 139.801 0 35.7 139.801 12 35.7 139.8 12 35.7 139.8 0 35.7 139.801 0</gml:posList>
                    </gml:LinearRing>
                  </gml:exterior>
                </gml:Polygon>
              </gml:surfaceMember>
              <gml:surfaceMember>
                <gml:Polygon>
                  <gml:exterior>
                    <gml:LinearRing>
                      <gml:posList>35.701 139.801 0 35.701 139.801 12 35.7 139.801 12 35.7 139.801 0 35.701 139.801 0</gml:posList>
                    </gml:LinearRing>
                  </gml:exterior>
                </gml:Polygon>
              </gml:surfaceMember>
              <gml:surfaceMember>
                <gml:Polygon>
                  <gml:exterior>
                    <gml:LinearRing>
                      <gml:posList>35.701 139.8 0 35.701 139.8 12 35.701 139.801 12 35.701 139.801 0 35.701 139.8 0</gml:posList>
                    </gml:LinearRing>
                  </gml:exterior>
                </gml:Polygon>
              </gml:surfaceMember>
              <gml:surfaceMember>
                <gml:Polygon>
                  <gml:exterior>
                    <gml:LinearRing>
                      <gml:posList>35.7 139.8 0 35.7 139.8 12 35.701 139.8 12 35.701 139.8 0 35.7 139.8 0</gml:posList>
                    </gml:LinearRing>
                  </gml:exterior>
                </gml:Polygon>
              </gml:surfaceMember>
            </gml:Shell>
          </gml:exterior>
        </gml:Solid>
      </core:lod1Solid>
      <con:dateOfConstruction>1998-10-15</con:dateOfConstruction>
      <con:height>
        <con:Height>
          <con:highReference>highestRoofEdge</con:highReference>
          <con:lowReference>lowestGroundPoint</con:lowReference>
          <con:status>measured</con:status>
          <con:value uom="m">12.0</con:value>
        </con:Height>
      </con:height>
      <bldg:class codeSpace="expected_output_codelists/Building_class.xml">5001</bldg:class>
      <bldg:function>0421</bldg:function>
      <bldg:storeysAboveGround>3</bldg:storeysAboveGround>
      <bldg:address>
        <core:Address>
          <core:xalAddress>
            <xAL:Address xmlns:xAL="urn:oasis:names:tc:ciq:xal:3">
              <xAL:Country>
                <xAL:NameElement>日本</xAL:NameElement>
              </xAL:Country>
              <xAL:Locality>
                <xAL:NameElement>架空市見本町</xAL:NameElement>
              </xAL:Locality>
              <xAL:Thoroughfare>
                <xAL:NameElement>試験通り</xAL:NameElement>
              </xAL:Thoroughfare>
            </xAL:Address>
          </core:xalAddress>
        </core:Address>
      </bldg:address>
    </bldg:Building>
  </core:cityObjectMember>
</core:CityModel>