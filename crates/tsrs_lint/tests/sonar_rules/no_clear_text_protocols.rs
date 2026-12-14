//! Integration tests for `no-clear-text-protocols` (S5332) and its exclusions engine,
//! ported from `internal/rules/no_clear_text_protocols/no_clear_text_protocols_test.go`
//! and `cleartext_protocol_exclusions_test.go`.

use rustc_hash::FxHashSet;
use tsrs_core::json::{self, Value};
use tsrs_lint::sonar_rules::no_clear_text_protocols::exclusions::{
    is_safe_without_tls, match_semantics, strip_java_whitespace,
};

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

const CORPUS_JSON: &str = r#"{
  "safeUrls": [
    "https://example.com",
    "sftp://example.com",
    "wss://acme.com",
    "ircs://acme.com",
    "http://localhost",
    "http://LOCALHOST:3000",
    "http://127.0.0.1:8080",
    "http://127.255.255.254/path",
    "http://[::1]/path",
    "http://[0:0:0:0:0:0:0:1]",
    "http://169.254.169.254/latest/meta-data/",
    "http://169.254.169.254/latest/api/token",
    "http://169.254.0.1/",
    "http://169.254.255.254/",
    "http://[fd00:ec2::254]/latest/meta-data/",
    "http://168.63.129.16/",
    "http://168.63.129.16:32526/vmAgentLog",
    "http://100.100.100.200/latest/meta-data/",
    "http://metadata.google.internal/computeMetadata/v1",
    "http://metadata.internal/",
    "http://10.0.2.2/",
    "http://10.0.2.3/",
    "http://10.0.2.15/",
    "http://host.docker.internal:8085/metrics",
    "http://gateway.docker.internal",
    "http://vault.vault.svc.cluster.local:8200",
    "http://auth-service.prod.svc.cluster.local:3001/auth",
    "http://otel-collector.observability.svc.cluster.local:4317",
    "http://www.w3.org/2001/XMLSchema",
    "http://www.w3.org/2005/sparql-results#",
    "http://www.w3.org/2005/Atom",
    "http://www.w3.org/1999/xhtml",
    "http://schemas.android.com/apk/res/android",
    "http://schemas.xmlsoap.org/soap/envelope/",
    "http://schemas.microsoft.com/winfx/2006/xaml",
    "http://www.sap.com/adt/core",
    "http://www.opengis.net/gml",
    "http://hl7.org/fhir",
    "http://unitsofmeasure.org",
    "http://purl.org/dc/elements/1.1/",
    "http://docs.oasis-open.org/wss/2004/01/oasis-200401-wss-wssecurity-utility-1.0.xsd",
    "http://xmlns.com/foaf/0.1/",
    "http://json-ld.org/contexts/person.jsonld",
    "http://schema.org/Person",
    "http://www.springframework.org/schema/beans",
    "http://maven.apache.org/POM/4.0.0",
    "http://dublincore.org/documents/dces/",
    "http://ogp.me/ns#",
    "http://example.com",
    "http://example.net",
    "http://example.org",
    "http://example.com/path/to/resource",
    "ftp://example.com/file",
    "http://api.example.com/v1/users",
    "http://something.example.com",
    "http://sub.example.org/path",
    "http://myservice.example",
    "http://api.myservice.example/v1",
    "http://myapi.test",
    "http://db.myapi.test:5432",
    "http://myapp.localhost",
    "http://service.myapp.localhost:8080",
    "http://127.1",
    "http://127.0.1",
    "http://127.1:8080/api",
    "ws://localhost",
    "ws://example.com",
    "telnet://127.0.0.1",
    "rtmp://example.com/live",
    "tftp://example.com/file",
    "gopher://example.com",
    "irc://localhost/channel",
    "smtp://localhost:25",
    "smtp://mail.example.com",
    "ldap://localhost/dc=example,dc=com",
    "ldap://127.0.0.1:389",
    "amqp://localhost/vhost",
    "amqp://example.com/queue",
    "mqtt://localhost:1883",
    "mqtt://broker.example.com",
    "imap://localhost:143",
    "imap://mail.example.com",
    "pop3://localhost:110",
    "pop3://mail.example.com",
    "nntp://news.example.com",
    "sip://localhost",
    "sip://example.com",
    "stomp://localhost:61613",
    "stomp://example.com",
    "http://user:password@localhost",
    "http://@localhost/api",
    "ftp://@localhost/file",
    "http://user:pass@example.com",
    "http://user:${password}@localhost",
    "http://localhost:${port}/api",
    "ftp://files.example.com:${port}/data",
    "ws://localhost:${port}/socket",
    "http://my_service.svc.cluster.local:8200",
    "http://my_app.example.com/path",
    "http://xml.apache.org/xslt",
    "http://schemas.openxmlformats.org/drawingml/2006/main",
    "http://rdfs.org/ns/void#",
    "http://schemas.google.com/g/2005",
    "http://a9.com/-/spec/opensearch/1.1/",
    "http://ns.adobe.com/xap/1.0/",
    "http://ltsc.ieee.org/xsd/LOM",
    "http://docbook.org/ns/docbook",
    "http://graphml.graphdrawing.org/graphml",
    "http://json-schema.org/draft-07/schema",
    "http://www.eclipse.org/emf/2002/Ecore",
    "http://www.mulesoft.org/schema/mule/core",
    "http://www.mulesoft.org/schema/mule/http",
    "http://jabber.org/protocol/disco#items",
    "http://jabber.org/protocol/pubsub#owner",
    "http://jabber.org/features/",
    "http://jabber.org/features/compress",
    "HTTP://JABBER.ORG/FEATURES/COMPRESS",
    "http://apache.org/xml/features/nonvalidating/load-dtd-grammar",
    "http://apache.org/xml/features/nonvalidating/load-external-dtd",
    "http://apache.org/xml/features/dom/create-entity-ref-nodes",
    "http://jabber.org/protocol/${node}",
    "http://apache.org/xml/features/${feature}",
    "http://local-kubernetes-hostname/something",
    "http://local-kubernetes-hostname:8080/something",
    "ws://my-service",
    "http://0x7f000001/",
    "http://0X7F000001/",
    "http://0x7fffffff/",
    "HTTP://LOCALHOST:8080",
    "FTP://127.0.0.1",
    "HTTP://metadata.google.internal",
    "http://WWW.W3.ORG/2001/XMLSchema",
    "  http://localhost  ",
    "http://www.w3.org/2000/svg",
    "HTTP://WWW.W3.ORG/2000/SVG",
    "http://www.w3.org:8080/2000/svg",
    "http://www.w3.org",
    "http://www.w3.org?query=value#fragment",
    "  http://www.w3.org/2000/svg  ",
    "http://www.mulesoft.org/schema",
    "http://www.eclipse.org/emf",
    "http://jabber.org/protocol/muc",
    "HTTP://JABBER.ORG/PROTOCOL/MUC",
    "http://jabber.org/protocol/<name>",
    "http://apache.org/xml/features/disallow-doctype-decl",
    "http://localhost:8080/api",
    "http://localhost:<port>",
    "http://127.1/api",
    "http://0x7f000001/api",
    "http://[::1]/api",
    "http://169.254.169.254/latest/meta-data",
    "http://10.0.2.2/api",
    "http://metadata.google.internal/api",
    "http://service.ns.svc.cluster.local",
    "http://example.org/api",
    "http://sub.example.org/api",
    "http://service.test/api",
    "http://my-service/api",
    "http://my-service/a[0]",
    "http://my-service/?a[0]=1",
    "http://my-service/#a[0]",
    "https://insecure.com",
    "not-a-url",
    "",
    "http://adnovum.ch/nevisidm/ws",
    "http://auth0.com/oauth/grant-type/password-realm",
    "http://bigcontent.io/cms/schema",
    "http://cv.iptc.org/newscodes/digitalsourcetype",
    "http://dashif.org/guidelines",
    "http://dashif.org/thumbnail_tile",
    "http://data.europa.eu/esco",
    "http://data.europa.eu/p27",
    "http://dbpedia.org/ontology",
    "http://dbpedia.org/property",
    "http://dbpedia.org/resource",
    "http://hapifhir.io/fhir",
    "http://macedir.org/entity-category",
    "http://metadatahub.bijnpo.nl/graph",
    "http://neverssl.com",
    "http://osmand.net/",
    "http://pds.nasa.gov/pds4",
    "http://powerbi.com/product/schema",
    "http://purl.oclc.org/ooxml",
    "http://snomed.info/sct",
    "http://terminology.hl7.org/CodeSystem",
    "http://tizen.org/feature",
    "http://tizen.org/system",
    "http://www.ebu.ch/metadata/ontologies",
    "http://www.garmin.com/xmlschemas",
    "http://www.iab.com/VAST",
    "http://www.ifxforum.org/IFX_150",
    "http://www.naxml.org/POSBO",
    "http://www.nlm.nih.gov/research/umls/rxnorm",
    "http://www.openarchives.org/OAI",
    "http://www.pcats.org/schema",
    "http://www.sat.gob.gt/face2",
    "http://www.sitemaps.org/schemas",
    "http://www.topografix.com/GPX",
    "HTTP://WWW.TOPOGRAFIX.COM/GPX/1/1",
    " \thttp://auth0.com/oauth/grant-type/password-realm\n",
    "http://neverssl.com?query=value",
    "http://osmand.net#identifier",
    "http://www.topografix.com/GPX?version=1#route",
    "http://www.topografix.com/GPXextra",
    "http://neverssl.com/",
    "http://osmand.net?mode=extensions#schema",
    "  http://www.topografix.com/GPX  ",
    "https://auth0.com/oauth/grant-type",
    "auth0.com/oauth/grant-type",
    "http://auth0.com/OAUTH/grant-type",
    "http://www.topografix.com/gpx",
    "http://auth0.com/oauth/grant-type extra",
    "http://auth0.com/oauth/grant-type\tmore",
    "http://auth0.com/oauth/grant-type\nmore",
    "http://auth0.com/oauth/grant-type\\extra",
    "http://osmand.net",
    "http://osmand.net/api",
    "http://neverssl.com/api",
    "http://NEVERSSL.COM:8080/api",
    "http://cyclonedx.org/schema/bom-1.5.schema.json",
    "HTTP://CYCLONEDX.ORG/SCHEMA/BOM-1.5.SCHEMA.JSON",
    "http://snomed.info/sct",
    "http://snomed.info/sct/900000000000207008/version/20210731",
    "http://snomed.info/id/22298006",
    "http://adlnet.gov/expapi/verbs/completed",
    "http://etherx.jabber.org/streams"
  ],
  "unsafeUrls": [
    "http://acme.com",
    "http://api.acme.com/v1/users",
    "ftp://files.acme.com",
    "HTTP://ACME.COM",
    "ws://acme.com",
    "telnet://acme.com",
    "rtmp://acme.com/live",
    "tftp://acme.com/file",
    "gopher://acme.com",
    "irc://acme.com/channel",
    "smtp://mail.acme.com",
    "ldap://acme.com/dc=acme,dc=com",
    "amqp://acme.com/vhost",
    "mqtt://broker.acme.com",
    "imap://mail.acme.com",
    "pop3://mail.acme.com",
    "nntp://news.acme.com",
    "sip://acme.com",
    "stomp://acme.com",
    "http://notexample.com",
    "http://example.com.evil.com",
    "http://localhost.evil.com",
    "http://127.0.0.1.evil.com",
    "http://169.254.169.254.evil.com",
    "http://metadata.google.internal.evil.com",
    "http://www.w3.org.evil.com/x",
    "http://schema.org.evil.com/Person",
    "http://www.mulesoft.org.evil.com/schema",
    "http://10.0.2.2.evil.com",
    "http://apache.org/",
    "http://apache.org.evil.com/xml/features/nonvalidating/load-dtd-grammar",
    "http://user:pass@apache.org/xml/features/disallow-doctype-decl",
    "http://jabber.org/other/${x}",
    "http://10.0.1.2/",
    "http://10.0.3.2/",
    "http://10.0.2.100/",
    "http://10.0.2.2555/",
    "http://www.w3.org@evil.com",
    "http://localhost@evil.com",
    "http://localhost:${password}@acme.com",
    "http://localhost:password@acme_corp.com",
    "  http://acme.com  ",
    "http://",
    "ftp://",
    "ws://",
    "http://foo bar.com",
    "http://[unclosed",
    "http://2130706433/",
    "http://[2001:db8::1]/path",
    "http://insecure.com",
    "ftp://insecure.com",
    "ws://insecure.com",
    "http://www.w3.org.anotherdomain.org/2000/svg",
    "http://localhost.anotherdomain.org",
    "http://example.org.anotherdomain.org",
    "http://jabber.org/",
    "http://jabber.org/other",
    "http://jabber.org/featuresx/compress",
    "http://jabber.org.anotherdomain.org/features/compress",
    "http://jabber.org:80/protocol/muc",
    "http://jabber.org/other/<name>",
    "http://apache.org/xml/featuresx/disallow-doctype-decl",
    "http://user:pass@jabber.org/protocol/muc",
    "http://www.w3.org@anotherdomain.org/2000/svg",
    "http://10.0.3.2/api",
    "http://2130706433",
    "http://0x08080808",
    "http://[2001:db8::1]",
    "http://metadatahub.bijnpo.nl/api",
    "http://identifier.invalid",
    "ftp://auth0.com/oauth/grant-type",
    "http://auth0.com",
    "http://auth0.com?oauth/grant-type",
    "http://auth0.com#oauth/grant-type",
    "http://auth0.com/api",
    "http://auth0.com:80/oauth/grant-type",
    "http://auth0.com:8080/oauth/grant-type",
    "http://sub.auth0.com/oauth/grant-type",
    "http://auth0.com./oauth/grant-type",
    "http://www.topografix.com.anotherdomain.org/GPX/1/1",
    "http://auth0.com.anotherdomain.org/oauth/grant-type/password-realm",
    "http://user@auth0.com/oauth/grant-type",
    "http://auth0.com@anotherdomain.org/oauth/grant-type",
    "http://auth0.com\\other/oauth/grant-type",
    "http://auth0.com/%6fauth/grant-type",
    "http://auth0.com/other/../oauth/grant-type",
    "http://neverssl.com.anotherdomain.org/api",
    "http://osmand.net.anotherdomain.org/api",
    "http://cyclonedx.org.evil.com/schema/bom-1.5.schema.json",
    "http://snomed.info.evil.com/sct",
    "http://adlnet.gov.evil.com/expapi/verbs/completed",
    "http://etherx.jabber.org.evil.com/streams",
    "http://cyclonedx.org/",
    "http://cyclonedx.org/other",
    "http://cyclonedx.org:${port}/schema/bom-1.5.schema.json",
    "http://user:pass@cyclonedx.org/schema/bom-1.5.schema.json",
    "http://snomed.info/",
    "http://snomed.info/browser/concepts",
    "http://snomed.info:${port}/sct"
  ]
}"#;

const CB_FIXTURE: &str = r#"import { Stack } from 'aws-cdk-lib';
import { CfnReplicationGroup } from 'aws-cdk-lib/aws-elasticache';
import { CfnStream, Stream, StreamEncryption } from 'aws-cdk-lib/aws-kinesis';
import { CfnLoadBalancer, LoadBalancer, LoadBalancingProtocol } from 'aws-cdk-lib/aws-elasticloadbalancing';
import {
  ApplicationListener,
  ApplicationLoadBalancer,
  ApplicationProtocol,
  CfnListener,
  NetworkListener,
  NetworkLoadBalancer,
  Protocol,
} from 'aws-cdk-lib/aws-elasticloadbalancingv2';

function compliant() {

  new CfnReplicationGroup(this, 'EncryptedGroup', unknownProps);

  new CfnReplicationGroup(this, 'EncryptedGroup', {
    transitEncryptionEnabled: { ...unknownProps }
  });

  new CfnReplicationGroup(this, 'EncryptedGroup', {
    transitEncryptionEnabled: unknownEncryption
  });

  new CfnReplicationGroup(this, 'EncryptedGroup', {
    transitEncryptionEnabled: true
  });

  new CfnReplicationGroup(this, 'EncryptedGroup', {
    'transitEncryptionEnabled': true
  });

  const encrypt = true;
  new CfnReplicationGroup(this, 'EncryptedGroup', {
    transitEncryptionEnabled: encrypt
  });

  const groupProps = { transitEncryptionEnabled: encrypt };
  new CfnReplicationGroup(this, 'EncryptedGroup', {
    ...groupProps
  });

  const groupArgs = [this, 'EncryptedGroup', { transitEncryptionEnabled: false} ];
  new CfnReplicationGroup(...groupArgs); // FN - not supporting arguments spread
}

function non_compliant() {

  new CfnReplicationGroup(this, 'UnencryptedGroup'); // Noncompliant {{Make sure that disabling transit encryption is safe here.}}
//    ^^^^^^^^^^^^^^^^^^^
  new CfnReplicationGroup(this, 'UnencryptedGroup', undefined); // Noncompliant {{Make sure that disabling transit encryption is safe here.}}
//    ^^^^^^^^^^^^^^^^^^^
  new CfnReplicationGroup(this, 'UnencryptedGroup', {}); // Noncompliant {{Make sure that disabling transit encryption is safe here.}}
//                                                  ^^
  new CfnReplicationGroup(this, 'UnencryptedGroup', {
    transitEncryptionEnabled: false // Noncompliant {{Make sure that disabling transit encryption is safe here.}}
//                            ^^^^^
  });
  new CfnReplicationGroup(this, 'UnencryptedGroup', {
    'transitEncryptionEnabled': false // Noncompliant {{Make sure that disabling transit encryption is safe here.}}
//                              ^^^^^
  });

  new CfnReplicationGroup(this, 'UnencryptedGroup', {
    'transitEncryptionEnabled': undefined // Noncompliant {{Make sure that disabling transit encryption is safe here.}}
  });

  const unencrypt = false;
  new CfnReplicationGroup(this, 'UnencryptedGroup', {
    transitEncryptionEnabled: unencrypt // Noncompliant {{Make sure that disabling transit encryption is safe here.}}
//                            ^^^^^^^^^
  });

  const transitEncryptionEnabled = false;
  new CfnReplicationGroup(this, 'UnencryptedGroup', {
    transitEncryptionEnabled // Noncompliant {{Make sure that disabling transit encryption is safe here.}}
//  ^^^^^^^^^^^^^^^^^^^^^^^^
  });

  const topicProps = { transitEncryptionEnabled: false };

  new CfnReplicationGroup(this, 'UnencryptedGroup', { // Noncompliant {{Make sure that disabling transit encryption is safe here.}}
    ...topicProps
  });
}

// AWS CDK Stream

class S5332NonCompliantKinesisStack extends Stack {
  constructor(scope, id, props) {
    super(scope, id, props);

    new Stream(this, 'stream-explicit-unencrypted', {
      encryption: StreamEncryption.UNENCRYPTED // Noncompliant {{Make sure that disabling stream encryption is safe here.}}
//                ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    });

    const encryption = StreamEncryption.UNENCRYPTED;
    new Stream(this, 'stream-explicit-unencrypted', {
      encryption // Noncompliant {{Make sure that disabling stream encryption is safe here.}}
//    ^^^^^^^^^^
    });
    new Stream(this, 'stream-explicit-unencrypted', {
      ...unknown,
      encryption // Noncompliant {{Make sure that disabling stream encryption is safe here.}}
//    ^^^^^^^^^^
    });

    new CfnStream(this, 'stream-explicit-unencrypted'); // Noncompliant {{Make sure that disabling stream encryption is safe here.}}
//      ^^^^^^^^^
    new CfnStream(this, 'stream-explicit-unencrypted', undefined); // Noncompliant {{Make sure that disabling stream encryption is safe here.}}
//      ^^^^^^^^^

    new CfnStream(this, 'stream-explicit-unencrypted', {}); // Noncompliant {{Make sure that disabling stream encryption is safe here.}}
//                                                     ^^

    new CfnStream(this, 'cfnstream-explicit-unencrypted', {
      streamEncryption: undefined // Noncompliant {{Make sure that disabling stream encryption is safe here.}}
//                      ^^^^^^^^^
    });
  }
}

class S5332CompliantKinesisStack extends Stack {
  constructor(scope, id, props) {
    super(scope, id, props);

    const encryptionKey = new Key(this, 'Key', {
      enableKeyRotation: true,
    });

    new Stream(this, 'stream-implicit-encrypted'); // Compliant, encryption is the default

    new Stream(this, 'stream-implicit-encrypted', undefined); // Compliant, encryption is the default

    new Stream(this, 'stream-implicit-encrypted', foo()); // Compliant, encryption is the default

    new Stream(this, 'stream-implicit-encrypted', unknown); // Compliant, encryption is the default

    new Stream(this, 'stream-implicit-encrypted', {}); // Compliant, encryption is the default

    new Stream(this, 'stream-implicit-encrypted', {
      encryption: undefined  // Compliant, encryption is the default
    });

    new Stream(this, 'stream-explicit-encrypted-selfmanaged', {
      encryption: StreamEncryption.KMS, // Compliant
      encryptionKey: encryptionKey,
    });

    new Stream(this, 'stream-explicit-encrypted-managed', {
      encryption: StreamEncryption.MANAGED // Compliant
    });

    new Stream(this, 'stream-explicit-encrypted-managed', {
      ...unknown,
      encryption: StreamEncryption.MANAGED // Compliant
    });

    new Stream(this, 'stream-explicit-encrypted-managed', {
      encryption: unknown // Compliant
    });

    new Stream(this, 'stream-explicit-encrypted-managed', {
      ...unknown,
      encryption: unknown // Compliant
    });

    const encryption = StreamEncryption.MANAGED;
    new Stream(this, 'stream-explicit-encrypted-managed', {
      encryption // Compliant
    });

    new CfnStream(this, 'cfnstream-explicit-encrypted', { // Compliant
      streamEncryption: {
        encryptionType: 'encryptionType',
        keyId: encryptionKey.keyId,
      }
    });
  }
}

function ELB() {
  new LoadBalancer(this, 'elb-tcp-dict', {
    vpc,
    internetFacing: true,
    healthCheck: {
      port: 80,
    },
    listeners: unknownListeners
  });

  const unsafeListener = {
    externalPort:10000,
    externalProtocol: LoadBalancingProtocol.TCP,
    internalPort:10000
  };

  const loadBalancer = new LoadBalancer(this, 'elb-tcp-dict', {
    vpc,
    internetFacing: true,
    healthCheck: {
      port: 80,
    },
    listeners: [
      {
        externalPort:10000,
        externalProtocol: LoadBalancingProtocol.TCP, // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
        //                ^^^^^^^^^^^^^^^^^^^^^^^^^
        internalPort:10000
      },
      unsafeListener, // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
      undefined
      ]
  });

  loadBalancer.addListener(unsafeListener); // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
  loadBalancer.addListener(unknownListener);
  loadBalancer.addListener({
    externalPort:10001,
    externalProtocol:LoadBalancingProtocol.TCP, // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
    internalPort:10001
  });
  loadBalancer.addListener({
    externalPort:10001,
    externalProtocol:LoadBalancingProtocol.SSL,
    internalPort:10001
  });
  loadBalancer.addListener({
    externalPort:10002,
    externalProtocol:LoadBalancingProtocol.HTTP, // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
    internalPort:10002
  });

  new CfnLoadBalancer(this, 'cfn-elb-tcp');
  new CfnLoadBalancer(this, 'cfn-elb-tcp', {});
  new CfnLoadBalancer(this, 'cfn-elb-tcp', {listeners: []});
  new CfnLoadBalancer(this, 'cfn-elb-tcp', {listeners});
  new CfnLoadBalancer(this, 'cfn-elb-tcp', {listeners: unknownListeners});
  new CfnLoadBalancer(this, 'cfn-elb-tcp', {listeners: undefined});
  new CfnLoadBalancer(this, 'cfn-elb-tcp', {listeners: [unknownListener]});
  new CfnLoadBalancer(this, 'cfn-elb-tcp', {listeners: [{protocol: undefined}]});
  new CfnLoadBalancer(this, 'cfn-elb-tcp', {listeners: [{protocol: 'TCP'}]}); // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}

  new CfnLoadBalancer(this, 'cfn-elb-tcp', {
    listeners: [{
      instancePort: '1000',
      loadBalancerPort: '1000',
      protocol: 'tcp', // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
      sslCertificateId: ''
    }]
  });
  new CfnLoadBalancer(this, 'cfn-elb-tcp', {
    listeners: [{
      instancePort: '1000',
      loadBalancerPort: '1000',
      protocol: 'ssl',
      sslCertificateId: ''
    },{
      instancePort: '1000',
      loadBalancerPort: '1000',
      sslCertificateId: ''
    },{
      instancePort: '1000',
      loadBalancerPort: '1000',
      protocol: 'HTTP', // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
      //        ^^^^^^
      sslCertificateId: ''
    },{
      instancePort: '1000',
      loadBalancerPort: '1000',
      protocol: 'tcp', // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
      //        ^^^^^
      sslCertificateId: ''
    }]
  });
  new CfnLoadBalancer(this, 'cfn-elb-tcp', {
    listeners: [{
      instancePort: '1000',
      loadBalancerPort: '1000',
      protocol: 'ssl',
      sslCertificateId: ''
    }]
  });
  new CfnLoadBalancer(this, 'cfn-elb-tcp', {listeners: [{instancePort: '1000'}]});
}

function ELBv2() {
  const alb = new ApplicationLoadBalancer(this, 'ALB', {
    vpc: vpc,
    internetFacing: true
  });

  alb.addListener('listener-http-default', {
    port: 8080,// Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
    //    ^^^^
    open: true
  });

  alb.addListener('listener-http-explicit', {
    protocol: ApplicationProtocol.HTTP, // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
//            ^^^^^^^^^^^^^^^^^^^^^^^^
    port: 8080,
    open: true
  });
  alb.addListener('listener-undefined');
  alb.addListener('listener-unknown', unknownParams);

  const listenerParams = {
    protocol: ApplicationProtocol.HTTP
  }
  const listenerParams2 = {
    protocol: undefined
  }
  const listenerParams3 = {
    port: 8080
  }

  alb.addListener('listener-http-explicit', listenerParams); //NonCompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
  //                                        ^^^^^^^^^^^^^^
  alb.addListener('listener-http-explicit', listenerParams2);
  alb.addListener('listener-http-explicit', listenerParams3); //NonCompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
  //                                        ^^^^^^^^^^^^^^^

  alb.addListener('listener-https-explicit', {
    protocol: ApplicationProtocol.HTTPS,
    port: 8080,
    open: true
  });

  new ApplicationListener(this, 'listener-http-implicit-constructor', {
    loadBalancer: alb,
    port: 8080, //Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
//        ^^^^
    open: true
  });

  new ApplicationListener(this, 'listener-http-implicit-constructor', listenerParams); //NonCompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
  //                                                                  ^^^^^^^^^^^^^^
  new ApplicationListener(this, 'listener-http-implicit-constructor', listenerParams2);
  new ApplicationListener(this, 'listener-http-implicit-constructor', listenerParams3); //NonCompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
  //                                                                  ^^^^^^^^^^^^^^^

  new ApplicationListener(this, 'listener-http-explicit-constructor', {
    loadBalancer: alb,
    protocol: ApplicationProtocol.HTTP, // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
//            ^^^^^^^^^^^^^^^^^^^^^^^^
    port: 8080,
    open: true
  });

  const nlb = new NetworkLoadBalancer(this, 'nlb', {
    vpc: vpc,
    internetFacing: true
  });

  nlb.addListener('listener-tcp-default', {// Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
    port: 1234
  });

  const nlbParams = {protocol: Protocol.TCP}
  const nlbParams2 = {protocol: Protocol.TLS}
  const nlbParams3 = {certificates: [], protocol: Protocol.TLS}
  const nlbParams4 = {certificates: []}
  const nlbParams5 = {certificates: ['certificate']}
  const nlbParams6 = {}

  nlb.addListener('listener-tcp-default', nlbParams);// Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
  nlb.addListener('listener-tcp-default', nlbParams2);
  nlb.addListener('listener-tcp-default', nlbParams3);
  nlb.addListener('listener-tcp-default', nlbParams4);// Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
  nlb.addListener('listener-tcp-default', nlbParams5);
  nlb.addListener('listener-tcp-default', nlbParams6);// Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
  nlb.addListener('listener-tcp-default', nlbParams7);
  nlb.addListener('listener-tcp-default');// Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}

  nlb.addListener('listener-tcp-explicit', {
    protocol: Protocol.TCP,// Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
    port: 1234
  });

  nlb.addListener('listener-tcp-implicit', {
    certificates: [], // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
//                ^^
    port: 1234
  });

  const emptyArray = [];

  nlb.addListener('listener-tcp-implicit', {
    certificates: emptyArray, // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
//                ^^^^^^^^^^
    port: 1234
  });

  nlb.addListener('listener-tcp-implicit', {
    certificates: ['foo'],
    port: 1234
  });

  new NetworkListener(this, 'listener-tcp-implicit', {  // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
    loadBalancer: nlb,
    port: 8080
  });

  new NetworkListener(this, 'listener-tcp-explicit', {
    loadBalancer: nlb,
    protocol: Protocol.TCP, //Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
    port: 8080
  });
  new NetworkListener(this, 'listener', nlbParams);// Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
  new NetworkListener(this, 'listener', nlbParams2);
  new NetworkListener(this, 'listener', nlbParams3);
  new NetworkListener(this, 'listener', nlbParams4);// Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
  new NetworkListener(this, 'listener', nlbParams5);
  new NetworkListener(this, 'listener', nlbParams6);// Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
  new NetworkListener(this, 'listener', nlbParams7);
  new NetworkListener(this, 'listener');// Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}


  const cfnListenerParams = {protocol: 'tcp'}
  const cfnListenerParams2 = {protocol: 'tls'}
  const cfnListenerParams3 = {protocol: 'https'}
  const cfnListenerParams4 = {protocol: 'TCP_UDP'}
  const cfnListenerParams5 = {protocol}
  const cfnListenerParams6 = {}
  const cfnListenerParams7 = {protocol: 'udp'}
  const cfnListenerParams8 = {protocol: 'tcp_udp'}

  new CfnListener(this, 'listener-http', {
    defaultActions: defaultActions,
    loadBalancerArn: alb.loadBalancerArn,
    protocol: "HTTP", // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
    port: 80
  });

  new CfnListener(this, 'listener-tcp', {
    defaultActions: defaultActions,
    loadBalancerArn: alb.loadBalancerArn,
    protocol: "TCP", // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
    port: 80
  });

  new CfnListener(this, 'listener-tcp', {
    defaultActions: defaultActions,
    loadBalancerArn: alb.loadBalancerArn,
    protocol: "tcp", // Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
    port: 80
  });

  new CfnListener(this, 'listener', cfnListenerParams);// Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
  new CfnListener(this, 'listener', cfnListenerParams2);
  new CfnListener(this, 'listener', cfnListenerParams3);
  new CfnListener(this, 'listener', cfnListenerParams4);// Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
  new CfnListener(this, 'listener', cfnListenerParams5);
  new CfnListener(this, 'listener', cfnListenerParams6);
  new CfnListener(this, 'listener', cfnListenerParams7);// Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
  new CfnListener(this, 'listener', cfnListenerParams8);// Noncompliant {{Make sure that using network protocols without an SSL/TLS underlay is safe here.}}
  new CfnListener(this, 'listener', cfnListenerParams9);
}"#;

struct CorpusData {
    safe_urls: Vec<String>,
    unsafe_urls: Vec<String>,
}

fn load_corpus() -> CorpusData {
    let Value::Object(root) = json::unmarshal(CORPUS_JSON).expect("valid corpus JSON") else {
        panic!("corpus JSON must be an object");
    };
    let read_list = |key: &str| -> Vec<String> {
        let Some(Value::Array(items)) = root.get(key) else {
            panic!("missing array `{key}` in corpus JSON");
        };
        items
            .iter()
            .map(|v| match v {
                Value::String(s) => s.clone(),
                _ => panic!("non-string entry in `{key}`"),
            })
            .collect()
    };
    CorpusData { safe_urls: read_list("safeUrls"), unsafe_urls: read_list("unsafeUrls") }
}

fn json_stringify(value: &str) -> String {
    let mut out = String::with_capacity(value.len() + 2);
    json::write_compact_string(&mut out, value);
    out
}

fn dedupe(values: &[String]) -> Vec<String> {
    let mut seen = FxHashSet::default();
    let mut out = Vec::with_capacity(values.len());
    for value in values {
        if seen.insert(value.as_str()) {
            out.push(value.clone());
        }
    }
    out
}

#[test]
fn test_uses_matching_operations_declared_by_commons() {
    let semantics = match_semantics();
    assert_eq!(semantics.host_patterns_semantics, "find");
    assert_eq!(semantics.safe_url_prefixes_semantics, "prefix");
    assert_eq!(semantics.safe_url_prefixes_target, "fullUrl");
}

#[test]
fn test_shared_corpus() {
    let corpus = load_corpus();
    assert_ne!(corpus.safe_urls, Vec::<String>::new());
    assert_ne!(corpus.unsafe_urls, Vec::<String>::new());
    for value in &corpus.safe_urls {
        assert!(is_safe_without_tls(value), "excludes the shared safe URL {value:?}: got false");
    }
    for value in &corpus.unsafe_urls {
        assert!(
            !is_safe_without_tls(value),
            "does not exclude the shared unsafe URL {value:?}: got true"
        );
    }
}

#[test]
fn test_is_safe_without_tls() {
    let cases = [
        // Local coverage until ACOMMONS-257 is included in the published shared corpus.
        ("empty user information", "http://@localhost/api", true),
        ("empty user information ftp", "ftp://@localhost/file", true),
        ("empty user information public", "http://@public.invalid/api", false),
        // ACOMMONS-288: Commons does not exempt this malformed URL; preserve current SonarJS behavior.
        ("malformed loopback", "http://@127.0.0.1/a[0]", true),
        // brackets in single-label URL paths, queries and fragments
        ("bracket path", "http://my-service/a[0]", true),
        ("bracket path port", "http://my-service:8080/a[0]", true),
        ("bracket path userinfo", "ftp://user@my-service/a[0]", true),
        ("bracket path empty userinfo", "http://@my-service/a[0]", true),
        ("bracket query", "http://my-service/?a[0]=1", true),
        ("bracket fragment", "http://my-service/#a[0]", true),
        // the single-label exception is limited to valid Java URI authorities
        ("port 65536", "http://my-service:65536/api", true),
        ("port above int", "http://my-service:2147483648/api", false),
        ("port placeholder", "http://my-service:<port>/api", false),
        ("underscore", "http://my_service/api", false),
        ("space in authority", "http://my-service evil.com/a[0]", false),
        ("space in path", "http://my-service/a b", true),
        ("bad percent in path", "http://my-service/%xy", true),
        ("brackets in userinfo", "http://user[name]@my-service/api", false),
        ("two fragments", "http://my-service/#a#b", true),
        // Engine-sensitive characters (JS /i has no long-s and Kelvin folding)
        ("long s in host pattern", "http://\u{017f}chemas.android.com/x", false),
        ("kelvin sign in host pattern", "http://host.doc\u{212a}er.internal/x", false),
        ("kelvin sign in single label", "http://\u{212a}service/api", false),
        ("long s in protocol", "ht\u{017f}://x", true),
        ("dotted capital I breaks imap prefix", "\u{0130}map://acme.com", true),
        ("dotted capital I breaks a safe prefix", "http://snomed.\u{0130}nfo/sct", false),
        ("upper case prefix", "HTTP://WWW.TOPOGRAFIX.COM/gpx/1/1", true),
        ("very long port", "http://my-service:99999999999999999999999/api", false),
        ("second :// ends the authority", "http://a:80://c", true),
        ("second :// with userinfo", "http://x@a:1://c", true),
        ("second :// after user:pass", "http://u:p@a:80://example.com", true),
        ("percent at end", "http://my-service%", false),
        ("percent escape in authority", "http://my-service%41/x", false),
    ];
    for (name, value, want) in cases {
        assert_eq!(
            is_safe_without_tls(value),
            want,
            "case `{name}`: is_safe_without_tls({value:?})"
        );
    }
}

#[test]
fn test_strip_java_whitespace() {
    let cases = [
        (" \tvalue\n ", "value"),
        ("\u{001c}\u{2003}value\u{2003}\u{001c}", "value"),
        ("\u{00a0}value\u{00a0}", "\u{00a0}value\u{00a0}"),
    ];
    for (input, want) in cases {
        assert_eq!(strip_java_whitespace(input), want, "strip_java_whitespace({input:?})");
    }
}

#[test]
fn test_no_clear_text_protocols() {
    let dir = minimal_fixture_dir();
    let corpus = load_corpus();

    let mut valid: Vec<ValidCase> = dedupe(&corpus.safe_urls)
        .into_iter()
        .map(|value| ValidCase::ts(json_stringify(&value)))
        .collect();
    valid.extend(valid_unit_cases());

    // A standalone bare scheme is allowed by the rule; concatenation must still report it.
    let mut invalid: Vec<InvalidCase> = dedupe(&corpus.unsafe_urls)
        .into_iter()
        .map(|value| {
            InvalidCase::ts(
                format!("{} + path", json_stringify(&value)),
                vec![ExpectedError::id("insecureProtocol")],
            )
        })
        .collect();
    invalid.extend(invalid_unit_cases());

    run_rule_tester(&dir, "no-clear-text-protocols", &valid, &invalid);
}

#[test]
fn test_no_clear_text_protocols_comment_based() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "no-clear-text-protocols",
        &[],
        &[InvalidCase::ts(
            CB_FIXTURE,
            vec![
                ExpectedError::at("replicationGroup", 51, 7).with_description(
                    "Make sure that disabling transit encryption is safe here.",
                ),
                ExpectedError::at("replicationGroup", 53, 7),
                ExpectedError::at("replicationGroup", 55, 53),
                ExpectedError::at("replicationGroup", 58, 31),
                ExpectedError::at("replicationGroup", 62, 33),
                ExpectedError::line("replicationGroup", 67),
                ExpectedError::at("replicationGroup", 72, 31),
                ExpectedError::at("replicationGroup", 78, 5),
                ExpectedError::line("replicationGroup", 84),
                ExpectedError::at("streamEncryptionDisabled", 96, 19).with_description(
                    "Make sure that disabling stream encryption is safe here.",
                ),
                ExpectedError::at("streamEncryptionDisabled", 102, 7),
                ExpectedError::at("streamEncryptionDisabled", 107, 7),
                ExpectedError::at("streamEncryptionDisabled", 111, 9),
                ExpectedError::at("streamEncryptionDisabled", 113, 9),
                ExpectedError::at("streamEncryptionDisabled", 116, 56),
                ExpectedError::at("streamEncryptionDisabled", 120, 25),
                ExpectedError::at("noSSLTLS", 210, 27).with_description(
                    "Make sure that using network protocols without an SSL/TLS underlay is safe here.",
                ),
                ExpectedError::line("noSSLTLS", 214),
                ExpectedError::line("noSSLTLS", 219),
                ExpectedError::line("noSSLTLS", 223),
                ExpectedError::line("noSSLTLS", 233),
                ExpectedError::line("noSSLTLS", 245),
                ExpectedError::line("noSSLTLS", 251),
                ExpectedError::at("noSSLTLS", 268, 17),
                ExpectedError::at("noSSLTLS", 274, 17),
                ExpectedError::at("noSSLTLS", 297, 11),
                ExpectedError::at("noSSLTLS", 303, 15),
                ExpectedError::at("noSSLTLS", 321, 45),
                ExpectedError::at("noSSLTLS", 324, 45),
                ExpectedError::at("noSSLTLS", 335, 11),
                ExpectedError::at("noSSLTLS", 340, 71),
                ExpectedError::at("noSSLTLS", 343, 71),
                ExpectedError::at("noSSLTLS", 348, 15),
                ExpectedError::line("noSSLTLS", 359),
                ExpectedError::line("noSSLTLS", 370),
                ExpectedError::line("noSSLTLS", 373),
                ExpectedError::line("noSSLTLS", 375),
                ExpectedError::line("noSSLTLS", 377),
                ExpectedError::line("noSSLTLS", 380),
                ExpectedError::at("noSSLTLS", 385, 19),
                ExpectedError::at("noSSLTLS", 393, 19),
                ExpectedError::line("noSSLTLS", 403),
                ExpectedError::line("noSSLTLS", 410),
                ExpectedError::line("noSSLTLS", 413),
                ExpectedError::line("noSSLTLS", 416),
                ExpectedError::line("noSSLTLS", 418),
                ExpectedError::line("noSSLTLS", 420),
                ExpectedError::line("noSSLTLS", 435),
                ExpectedError::line("noSSLTLS", 442),
                ExpectedError::line("noSSLTLS", 449),
                ExpectedError::line("noSSLTLS", 453),
                ExpectedError::line("noSSLTLS", 456),
                ExpectedError::line("noSSLTLS", 459),
                ExpectedError::line("noSSLTLS", 460),
            ],
        )],
    );
}

fn valid_unit_cases() -> Vec<ValidCase> {
    vec![
        ValidCase::ts(r#"fetch("HTTP://WWW.TOPOGRAFIX.COM/gpx/1/1");"#),
        ValidCase::ts(
            r"
      ga.src = ('https:' == document.location.protocol ? 'https://ssl' : 'http://www')
        + '.google-analytics.com/ga.js';
      ",
        ),
        ValidCase::ts(
            r#"
      // Non sensitive url scheme
      url = "https://";
      url = "sftp://";
      url = "ftps://";
      url = "scp://";
      url = "ssh://";
      url = "wss://";
      url = "ircs://";
      url = "smtps://";
      url = "ldaps://";

      // We only report strings starting with the sensitive url scheme.
      doc = "See http://exemple.com";
      doc = "See ftp://exemple.com";
      doc = "See telnet://exemple.com";
      doc = "See ws://exemple.com";
      doc = "See mqtt://exemple.com";

      // New cleartext protocols — safe because of internal/documentation host
      url = "ws://localhost";
      url = "ws://example.com";
      url = "irc://localhost/channel";
      url = "smtp://localhost:25";
      url = "smtp://mail.example.com";
      url = "ldap://localhost/dc=example,dc=com";
      url = "amqp://localhost/vhost";
      url = "amqp://example.com/queue";
      url = "mqtt://localhost:1883";
      url = "mqtt://broker.example.com";
      url = "imap://localhost:143";
      url = "pop3://localhost:110";
      url = "sip://localhost";
      url = "stomp://localhost:61613";
      url = "rtmp://example.com/live";
      url = "gopher://example.com";
      url = "tftp://example.com/file";
      url = "nntp://news.example.com";

      // Loopback — including abbreviated IPv4 forms valid on POSIX systems (APPSEC-3388)
      url = "http://localhost";
      url = "http://127.0.0.1";
      url = "http://127.255.255.254/path";
      url = "http://127.1";
      url = "http://127.0.1";
      url = "http://[::1]/path";
      url = "ftp://user@localhost";

      // Cloud IMDS — link-local range (169.254.0.0/16) and named endpoints
      url = "http://169.254.169.254/latest/meta-data/";
      url = "http://[fd00:ec2::254]/latest/meta-data/";
      url = "http://168.63.129.16/";
      url = "http://100.100.100.200/latest/meta-data/";
      url = "http://metadata.google.internal/computeMetadata/v1";
      url = "http://metadata.internal/";

      // Docker internal hostnames
      url = "http://host.docker.internal:8085/metrics";
      url = "http://gateway.docker.internal";

      // Kubernetes cluster-internal DNS
      url = "http://vault.vault.svc.cluster.local:8200";
      url = "http://auth-service.prod.svc.cluster.local:3001/auth";

      // Template placeholders — lenient fallback prevents false positives
      url = "http://localhost:${port}/api";
      url = "http://user:${password}@localhost";
      "#,
        ),
        ValidCase::ts(
            r#"
      const nodemailer = require("nodemailer");

      let transporter = nodemailer.createTransport({
        secure: true,
      });
      "#,
        ),
        ValidCase::ts(
            r#"
      const nodemailer = require("nodemailer");

      let transporter = nodemailer.createTransport();
      "#,
        ),
        ValidCase::ts(
            r#"
      const nodemailer = require("nodemailer");

      let transporter = nodemailer.createTransport({
        requireTLS: true,
      });
      "#,
        ),
        ValidCase::ts(
            r#"
      const nodemailer = require("nodemailer");

      let transporter = nodemailer.createTransport({
        port: 465, // Compliant (port 465 enables encryption automatically)
      });
      "#,
        ),
        ValidCase::ts(
            r"
      var Client = require('ftp');
      var c = new Client();
      c.connect({
        'secure': true
      });
      ",
        ),
        ValidCase::ts(
            r"
      var Client = require('ftp');
      var c = new Client();
      c.connect();
      ",
        ),
        ValidCase::ts(
            r"
      require('some-module');
      require();
      import * as estree from 'estree';
      ",
        ),
        ValidCase::ts(
            r#"
      const nodemailer = require("nodemailer");

      let transporter = nodemailer.createTransport({ // OK
        secure: false,
        requireTLS: someGlobalVar,
        port: 1234
      });
      "#,
        ),
        ValidCase::ts(
            r#"
      // Bare protocol strings are not flagged — only flagged when used in concatenation
      url = "http://";
      url = "ftp://";
      url = "ws://";
      url = "mqtt://";

      // Protocol used as a check or transformation is not flagged
      url = 'http://'.replace('', foo);
      url = 'http://'.replace('', foo) + bar;
      url.startsWith("http://");

      // Protocol appearing mid-string is not flagged — rule only triggers when the string starts with the protocol
      doc = "Make sure to use https instead of http://";
      doc = "some text that mentions http://";
      "#,
        ),
        ValidCase::ts(
            r#"
      // IANA-reserved documentation / placeholder domains
      url = "http://example.example";
      url = "http://subdomain.example.example";
      url = "http://example.com";
      url = "http://someSubdomain.example.com";
      url = "http://example.net";
      url = "http://example.org";
      url = "http://someSubdomain.example.org";
      url = "http://example.test";
      url = "http://subdomain.example.test";
      url = "http://myservice.example";
      url = "http://myapi.test";
      url = "http://db.myapi.test:5432";
      url = "http://myapp.localhost";
      "#,
        ),
        ValidCase::ts(
            r#"
      url = "http://xmlns.com";
      "#,
        ),
        ValidCase::ts(
            r"
      import * as ses from '@aws-sdk/client-ses';
      import nodemailer from 'nodemailer';

      const sesClient = new ses.SES({ region: AWS_REGION });
      const transporter = nodemailer.createTransport({
        SES: {
          ses: sesClient,
          aws: ses,
        },
      });",
        ),
        ValidCase::ts(
            r#"
      const bom = { "$schema": "http://cyclonedx.org/schema/bom-1.5.schema.json" };
      "#,
        ),
        ValidCase::ts(
            r#"
      const SNOMED_SYSTEM = "http://snomed.info/sct";

      function isSnomed(coding) {
        return coding.system === SNOMED_SYSTEM;
      }
      "#,
        ),
        ValidCase::ts(
            r"
        // Namespace URI authorities — existing entries
        url = 'http://schemas.microsoft.com/ws/2008/06/identity/claims/groups';
        url = 'http://schemas.microsoft.com/identity/claims/displayname';
        url = 'http://schemas.microsoft.com';
        url = 'http://www.w3.org/2001/XMLSchema';
        url = 'http://schemas.xmlsoap.org/soap/envelope/';

        // Namespace URI authorities — added from CleartextProtocolFilter
        url = 'http://schemas.android.com/apk/res/android';
        url = 'http://hl7.org/fhir';
        url = 'http://schema.org/Person';
        url = 'http://www.springframework.org/schema/beans';
        url = 'http://maven.apache.org/POM/4.0.0';
        url = 'http://ogp.me/ns#';

        // Namespace URI authorities — added for JS-2368 (spec-mandated identifiers, never dereferenced)
        url = 'http://adlnet.gov/expapi/verbs/completed';
        url = 'http://jabber.org/protocol/muc';
        url = 'http://etherx.jabber.org/streams';

        // XMPP stream-feature namespaces live under /features/, not /protocol/
        url = 'http://jabber.org/features/iq-auth';
        url = 'http://jabber.org/features/iq-register';
        url = 'http://jabber.org/features/compress';
      ",
        ),
        ValidCase::ts(
            r#"
        url = "http://www.w3.org:${port}/2001/XMLSchema";
      "#,
        ),
    ]
}

fn invalid_unit_cases() -> Vec<InvalidCase> {
    vec![
        InvalidCase::ts(
            r#"
      url = "http://snomed.info/other";
      url = "http://cyclonedx.org:${port}/schema/bom-1.5.schema.json";
      url = "HTTP://CYCLONEDX.ORG:${port}/schema/bom-1.5.schema.json";
      "#,
            vec![ExpectedError::id("insecureProtocol"); 3],
        ),
        InvalidCase::ts(
            r#"
      fetch("http://www.topografix.com/api");
      fetch("http://www.topografix.com.anotherdomain.org/GPX/1/1");
      "#,
            vec![ExpectedError::id("insecureProtocol"); 2],
        ),
        InvalidCase::ts(
            r#"
      url = "http://192.168.0.1";
      url = "http://10.1.1.123";
      url = "http://subdomain.exemple.com";
      url = "ftp://anonymous@exemple.com";
      url = "telnet://anonymous@exemple.com";
      "#,
            vec![ExpectedError::id("insecureProtocol"); 5],
        ),
        InvalidCase::ts(
            r#"
      // New cleartext protocols — public hosts must be flagged
      url = "ws://acme.com";
      url = "rtmp://acme.com/live";
      url = "tftp://acme.com/file";
      url = "gopher://acme.com";
      url = "irc://acme.com/channel";
      url = "smtp://mail.acme.com";
      url = "ldap://acme.com/dc=acme,dc=com";
      url = "amqp://acme.com/vhost";
      url = "mqtt://broker.acme.com";
      url = "imap://mail.acme.com";
      url = "pop3://mail.acme.com";
      url = "nntp://news.acme.com";
      url = "sip://acme.com";
      url = "stomp://acme.com";
      "#,
            vec![ExpectedError::id("insecureProtocol"); 14],
        ),
        InvalidCase::ts(
            r#"
      url = "ws://acme.com"; // Using ws protocol is insecure. Use wss instead.
      "#,
            vec![
                ExpectedError::id("insecureProtocol")
                    .with_description("Using ws protocol is insecure. Use wss instead."),
            ],
        ),
        InvalidCase::ts(
            r#"
      url = "smtp://mail.acme.com"; // Using smtp protocol is insecure. Use smtps instead.
      "#,
            vec![
                ExpectedError::id("insecureProtocol")
                    .with_description("Using smtp protocol is insecure. Use smtps instead."),
            ],
        ),
        InvalidCase::ts(
            r#"
      url = "mqtt://broker.acme.com"; // Using mqtt protocol is insecure. Use mqtts instead.
      "#,
            vec![
                ExpectedError::id("insecureProtocol")
                    .with_description("Using mqtt protocol is insecure. Use mqtts instead."),
            ],
        ),
        InvalidCase::ts(
            r"
      var Client = require('ftp');
      var c = new Client();
      c.connect({
        'secure': false
      });
      ",
            vec![
                ExpectedError::at("insecureProtocol", 4, 7).with_description(
                    "Using ftp protocol is insecure. Use sftp, scp or ftps instead.",
                ),
            ],
        ),
        InvalidCase::ts(
            r#"
      const nodemailer = require("nodemailer");

      let transporter = nodemailer.createTransport({
        secure: false,
        requireTLS: false,
        port: 1234
      });
      "#,
            vec![ExpectedError::id("insecureProtocol")],
        ),
        InvalidCase::ts(
            r"
      require('telnet-client');
      import * as telnet from 'telnet-client';
      ",
            vec![ExpectedError::id("insecureProtocol"); 2],
        ),
        InvalidCase::ts(
            r#"
      url = "http://someUrl.com?url=test.com";
      "#,
            vec![ExpectedError::id("insecureProtocol")],
        ),
        InvalidCase::ts(
            r#"
      // test.com is a real public domain, not a reserved TLD
      url = "http://test.com";
      url = "http://someSubdomain.test.com";
      "#,
            vec![ExpectedError::id("insecureProtocol"); 2],
        ),
        InvalidCase::ts(
            r#"
      // Safe-host-as-prefix attacks must not be allowed through
      url = "http://localhost.evil.com";
      url = "http://127.0.0.1.evil.com";
      url = "http://169.254.169.254.evil.com";
      url = "http://metadata.google.internal.evil.com";
      url = "http://www.w3.org.evil.com/x";
      url = "http://schema.org.evil.com/Person";

      // JS-2368: same attack against the newly-added namespace authorities
      url = "http://cyclonedx.org.evil.com/schema/bom-1.5.schema.json";
      url = "http://snomed.info.evil.com/sct";
      url = "http://adlnet.gov.evil.com/expapi/verbs/completed";
      url = "http://jabber.org.evil.com/protocol/muc";
      url = "http://etherx.jabber.org.evil.com/streams";
      "#,
            vec![ExpectedError::id("insecureProtocol"); 11],
        ),
        InvalidCase::ts(
            r#"
      // jabber.org is a live public XMPP server: only its /protocol/ and /features/ XEP
      // namespaces are exempt, real endpoints on that host stay reported
      url = "http://jabber.org/http-bind";
      url = "http://jabber.org:5280/http-bind";
      url = "http://jabber.org";
      // the path prefixes are anchored on the trailing slash
      url = "http://jabber.org/features";
      // A port placeholder prevents matching the shared full-URL prefix
      url = "http://jabber.org:${port}/protocol/muc";
      "#,
            vec![ExpectedError::id("insecureProtocol"); 5],
        ),
        InvalidCase::ts(
            r#"
      url = "http://someSubdomain.xmlns.com";
      url = "http://someUrl.com?url=xmlns.com";
      "#,
            vec![ExpectedError::id("insecureProtocol"); 2],
        ),
        InvalidCase::ts(
            r"
      url = 'http://' + something;
      ",
            vec![ExpectedError::id("insecureProtocol")],
        ),
        InvalidCase::ts(
            r#"
      url = "http://0001::1";
      url = "http://dead:beef::1";
      url = "http://::dead:beef:1";
      "#,
            vec![ExpectedError::id("insecureProtocol"); 3],
        ),
        InvalidCase::ts(
            r#"
      url = "http://::1"; // Noncompliant — malformed IPv6 URL (brackets required: http://[::1])
      "#,
            vec![ExpectedError::id("insecureProtocol")],
        ),
        InvalidCase::ts(
            r"
      import * as ses from '@aws-sdk/client-ses';
      import * as fakeSes from 'fake-client-ses';
      import nodemailer from 'nodemailer';

      const sesClient = new ses.SES({ region: AWS_REGION });
      const fakeSesClient = new fakeSes.SES({ region: AWS_REGION });

      nodemailer.createTransport({
        SES: undefined,
      });

      nodemailer.createTransport({
        SES: {
          ses: sesClient,
        },
      });
      
      nodemailer.createTransport({
        SES: {
          ses: fakeSesClient,
        },
      });

      nodemailer.createTransport({
        SES: {
          aws: ses,
        },
      });

      nodemailer.createTransport({
        SES: {
          aws: fakeSes,
        },
      });

      nodemailer.createTransport({
        SES: {
          ses: undefined,
          aws: ses,
        },
      });

      nodemailer.createTransport({
        SES: {
          ses: sesClient,
          aws: undefined,
        },
      });
      ",
            vec![ExpectedError::id("insecureProtocol"); 7],
        ),
    ]
}
