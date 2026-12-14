//! Integration tests for `weak-ssl` (S4423),
//! ported from `internal/rules/weak_ssl/weak_ssl_test.go`.

use crate::helpers::{ExpectedError, InvalidCase, ValidCase, minimal_fixture_dir, run_rule_tester};

fn use_secure(n: usize) -> Vec<ExpectedError> {
    vec![ExpectedError::id("useSecureTLS"); n]
}

fn min_tls(n: usize) -> Vec<ExpectedError> {
    vec![ExpectedError::id("useMinimumTLS"); n]
}

#[test]
fn test_weak_ssl() {
    let dir = minimal_fixture_dir();
    run_rule_tester(
        &dir,
        "weak-ssl",
        &[
            ValidCase::ts(
                r"
      const tls = require('tls');
      const constants = require('constants');
      tls.connect({
        minVersion: 'TLSv1.2',
        maxVersion: 'TLSv1.2'
      });
      
      tls.connect(port, {
        minVersion: 'TLSv1.2',
        maxVersion: 'TLSv1.3'
      });
      
      tls.connect(port, url, {
        minVersion: 'TLSv1.3',
        maxVersion: 'TLSv1.3'
      });
    ",
            ),
            ValidCase::ts(
                r"
      const request = require('request');
      const constants = require('constants');
      
      var socket5 = request.get({
          url: 'https://www.google.com/',
                    
          secureProtocol: 'TLSv1_2_method' // Compliant
      });
      ",
            ),
            ValidCase::ts(
                r"
    const https = require('https');
    
    var options17 = {
      hostname: 'www.google.com',
      port: 443,
      path: '/',
      method: 'GET',
      secureProtocol: 'TLSv1_2_method'
    };

    https.request(options17, (res) => {
      console.log('statusCode:', res.statusCode);
      console.log('headers:', res.headers);
    
      res.on('data', (d) => {
        process.stdout.write(d);
      });
    }); ",
            ),
            ValidCase::ts(
                r"
        var options3 = {
          hostname: 'www.google.com',
          port: 443,
          path: '/',
          method: 'GET',
          secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1 | constants.SSL_OP_NO_TLSv1_1
        };
        
        var req3 = https.request(options3, (res) => {
          console.log('statusCode:', res.statusCode);
          console.log('headers:', res.headers);
        
          res.on('data', (d) => {
            process.stdout.write(d);
          });
        }); // Compliant
      ",
            ),
            ValidCase::ts(
                r"
      const https = require('https');
      const constants = require('constants');
      
      var options = {
        hostname: 'www.google.com',
        port: 443,
        path: '/',
        method: 'GET',
        secureOptions: opts() | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1
      };
      
      var req = https.request(options, (res) => {
        console.log('statusCode:', res.statusCode);
        console.log('headers:', res.headers);
      
        res.on('data', (d) => {
          process.stdout.write(d);
        });
      });
      ",
            ),
        ],
        &[
            InvalidCase::ts(
                r"
      const tls = require('node:tls');
      const constants = require('constants');
      tls.connect({
        minVersion: 'TLSv1.1',
      });
      ",
                min_tls(1),
            ),
            InvalidCase::ts(
                r"
      const tls = require('tls');
      const constants = require('constants');
      tls.connect({
        minVersion: 'TLSv1.1',
        maxVersion: 'TLSv1.2'
      });
      ",
                vec![
                    ExpectedError::at("useMinimumTLS", 5, 21)
                        .with_description("Change 'minVersion' to use at least TLS v1.2."),
                ],
            ),
            InvalidCase::ts(
                r"
      const tls = require('tls');
      const constants = require('constants');
      tls.connect({
        minVersion: 'TLSv1.1',
        maxVersion: 'TLSv1.1'
      });
      
      tls.connect(port, {
        minVersion: 'TLSv1.1',
      });
      
      tls.connect(port, url, {
        maxVersion: 'TLSv1.1'
      });
    ",
                min_tls(4),
            ),
            InvalidCase::ts(
                r"
      const https = require('https');
      const constants = require('constants');
      
      var options23 = {
        minVersion: 'TLSv1.1',  // Noncompliant
        maxVersion: 'TLSv1.1' // Noncompliant
      }
      
      var req23 = https.request(options23);
      ",
                vec![
                    ExpectedError::at("useMinimumTLS", 6, 21)
                        .with_description("Change 'minVersion' to use at least TLS v1.2."),
                    ExpectedError::at("useMinimumTLS", 7, 21)
                        .with_description("Change 'maxVersion' to use at least TLS v1.2."),
                ],
            ),
            InvalidCase::ts(
                r"
      const https = require('node:https');
      const constants = require('node:constants');

      var options23 = {
        minVersion: 'TLSv1.1',  // Noncompliant
        maxVersion: 'TLSv1.1' // Noncompliant
      }

      var req23 = https.request(options23);
      ",
                min_tls(2),
            ),
            InvalidCase::ts(
                r"
        const request = require('request');
        const constants = require('constants');

        var socket25 = request.get({
            url: 'https://www.google.com/',
            minVersion: 'TLSv1.1',  // Noncompliant
            maxVersion: 'TLSv1.1' // Noncompliant
        }); // Noncompliant
      ",
                min_tls(2),
            ),
            InvalidCase::ts(
                r"
      const https = require('https');
      const constants = require('constants');
      var options5 = {
        secureProtocol: 'SSLv3_method'
      }

      var req5 = https.request(options5);      
      ",
                vec![
                    ExpectedError::at("useMinimumTLS", 5, 25)
                        .with_description("Change 'secureProtocol' to use at least TLS v1.2."),
                ],
            ),
            InvalidCase::ts(
                r"
      const request = require('request');
      const constants = require('constants');
      
      var socket18 = request.get({
          url: 'https://www.google.com/',
          secureProtocol: 'DTLSv1_client_method' // Noncompliant
      });
      ",
                min_tls(1),
            ),
            InvalidCase::ts(
                r"
      const https = require('https');
      const constants = require('constants');
      
      var options = {
        hostname: 'www.google.com',
        port: 443,
        path: '/',
        method: 'GET',
        secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1 
      };
      
      var req = https.request(options, (res) => {
        console.log('statusCode:', res.statusCode);
        console.log('headers:', res.headers);
      
        res.on('data', (d) => {
          process.stdout.write(d);
        });
      });
            ",
                vec![
                    ExpectedError::at("useSecureTLS", 10, 9).with_description(
                        "Change 'secureOptions' to allow only secure TLS versions.",
                    ),
                ],
            ),
            InvalidCase::ts(
                r"        
        const tls = require('tls');
        const constants = require('constants');
        var options1 = {
          secureOptions: constants.SSL_OP_NO_SSLv2 | constants.SSL_OP_NO_SSLv3 | constants.SSL_OP_NO_TLSv1 
        };
        
        tls.createSecureContext(options1);    
      ",
                use_secure(1),
            ),
            InvalidCase::ts(
                r"        
        const tls = require('tls');
        const c = require('constants');
        var options1 = {
          secureOptions: c.SSL_OP_NO_SSLv2 | c.SSL_OP_NO_SSLv3 | c.SSL_OP_NO_TLSv1 
        };
        
        tls.createSecureContext(options1);    
      ",
                use_secure(1),
            ),
            // cb.fixture.js
            InvalidCase::ts(
                r#"import agw from 'aws-cdk-lib/aws-apigateway';
import es from 'aws-cdk-lib/aws-elasticsearch';
import oss from 'aws-cdk-lib/aws-opensearchservice';

function f(unknownValue) {
  //wrong prop values
  new agw.CfnDomainName(this, 'Example', {
    securityPolicy: 'TLS_1_0' // NonCompliant {{Change this code to enforce TLS 1.2 or above.}}
    //              ^^^^^^^^^
  });

  new agw.DomainName(this, 'Example', {
    securityPolicy: agw.SecurityPolicy.TLS_1_0, // NonCompliant {{Change this code to enforce TLS 1.2 or above.}}
    //              ^^^^^^^^^^^^^^^^^^^^^^^^^^
  });

  new es.CfnDomain(this, 'Example', {
    domainEndpointOptions: {
      tlsSecurityPolicy: 'Policy-Min-TLS-1-0-2019-07', // NonCompliant {{Change this code to enforce TLS 1.2 or above.}}
      //                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    },
  });

  new es.Domain(this, 'ExplicitlyNonCompliant', {
    tlsSecurityPolicy: es.TLSSecurityPolicy.TLS_1_0, // NonCompliant {{Change this code to enforce TLS 1.2 or above.}}
    //                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  });

  new oss.CfnDomain(this, 'Example', {
    domainEndpointOptions: {
      tlsSecurityPolicy: 'Policy-Min-TLS-1-0-2019-07', // NonCompliant {{Change this code to enforce TLS 1.2 or above.}}
      //                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^
    },
  });

  new oss.Domain(this, 'Example', {
    tlsSecurityPolicy: oss.TLSSecurityPolicy.TLS_1_0, // NonCompliant {{Change this code to enforce TLS 1.2 or above.}}
    //                 ^^^^^^^^^^^^^^^^^^^^^^^^^^^^^
  });

  const opts = {};
  //ignore spreads on arguments
  new agw.CfnDomainName(...opts);
  //doesn't match fqn
  new CfnDomainName(this, 'Example');

//missing props
  new agw.CfnDomainName(this, 'Example');  // NonCompliant {{Change this code to enforce TLS 1.2 or above.}}
  new agw.DomainName(this, 'Example');
  new es.CfnDomain(this, 'Example'); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new es.Domain(this, 'ExplicitlyNonCompliant'); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new oss.CfnDomain(this, 'Example'); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new oss.Domain(this, 'Example'); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}

  new agw.CfnDomainName(this, 'Example', undefined);  // NonCompliant {{Change this code to enforce TLS 1.2 or above.}}
  new agw.DomainName(this, 'Example', undefined);
  new es.CfnDomain(this, 'Example', undefined); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new es.Domain(this, 'ExplicitlyNonCompliant', undefined); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new oss.CfnDomain(this, 'Example', undefined); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new oss.Domain(this, 'Example', undefined); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}

  new agw.CfnDomainName(this, 'Example', {securityPolicy: undefined}); // NonCompliant {{Change this code to enforce TLS 1.2 or above.}}
  new agw.DomainName(this, 'Example', {securityPolicy: undefined});
  new es.CfnDomain(this, 'Example', {domainEndpointOptions: {tlsSecurityPolicy: undefined}}); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new es.CfnDomain(this, 'Example', {domainEndpointOptions: {}}); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new es.CfnDomain(this, 'Example', {domainEndpointOptions: undefined}); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new es.Domain(this, 'ExplicitlyNonCompliant', {tlsSecurityPolicy: undefined}); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new oss.CfnDomain(this, 'Example', {domainEndpointOptions: {tlsSecurityPolicy: undefined}}); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new oss.CfnDomain(this, 'Example', {domainEndpointOptions: {}}); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new oss.CfnDomain(this, 'Example', {domainEndpointOptions: undefined}); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new oss.Domain(this, 'Example', {tlsSecurityPolicy: undefined}); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}

  new agw.CfnDomainName(this, 'Example', opts); // NonCompliant {{Change this code to enforce TLS 1.2 or above.}}
  new agw.DomainName(this, 'Example', opts);
  new es.CfnDomain(this, 'Example', opts); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new es.Domain(this, 'ExplicitlyNonCompliant', opts); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new oss.CfnDomain(this, 'Example', opts); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}
  new oss.Domain(this, 'Example', opts); // NonCompliant {{Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above.}}

//unknown props
  new agw.CfnDomainName(this, 'Example', unknownValue);
  new agw.DomainName(this, 'Example', unknownValue);
  new es.CfnDomain(this, 'Example', unknownValue);
  new es.Domain(this, 'ExplicitlyNonCompliant', unknownValue);
  new oss.CfnDomain(this, 'Example', unknownValue);
  new oss.Domain(this, 'Example', unknownValue);

  new agw.CfnDomainName(this, 'Example', {...unknownValue});
  new agw.DomainName(this, 'Example', {...unknownValue});
  new es.CfnDomain(this, 'Example', {...unknownValue});
  new es.Domain(this, 'ExplicitlyNonCompliant', {...unknownValue});
  new oss.CfnDomain(this, 'Example', {...unknownValue});
  new oss.Domain(this, 'Example', {...unknownValue});

  new agw.CfnDomainName(this, 'Example', {securityPolicy: unknownValue});
  new agw.DomainName(this, 'Example', {securityPolicy: unknownValue});
  new es.CfnDomain(this, 'Example', {domainEndpointOptions: {tlsSecurityPolicy: unknownValue}});
  new es.CfnDomain(this, 'Example', {domainEndpointOptions: unknownValue});
  new es.Domain(this, 'ExplicitlyNonCompliant', {tlsSecurityPolicy: unknownValue});
  new oss.CfnDomain(this, 'Example', {domainEndpointOptions: {tlsSecurityPolicy: unknownValue}});
  new oss.CfnDomain(this, 'Example', {domainEndpointOptions: unknownValue});
  new oss.Domain(this, 'Example', {tlsSecurityPolicy: unknownValue});


  new agw.CfnDomainName(this, 'Example', {securityPolicy: 'TLS_1_2'});
  new agw.DomainName(this, 'Example', {securityPolicy: agw.SecurityPolicy.TLS_1_2});
  new es.CfnDomain(this, 'Example', {domainEndpointOptions: {tlsSecurityPolicy: 'Policy-Min-TLS-1-2-2019-07'}});
  new es.Domain(this, 'ExplicitlyNonCompliant', {tlsSecurityPolicy: es.TLSSecurityPolicy.TLS_1_2});
  new oss.CfnDomain(this, 'Example', {domainEndpointOptions: {tlsSecurityPolicy: 'Policy-Min-TLS-1-2-2019-07'}});
  new oss.Domain(this, 'Example', {tlsSecurityPolicy: oss.TLSSecurityPolicy.TLS_1_2});

  // tls >= 1.2 with perfect forward secrecy
  new es.CfnDomain(this, 'Example', {domainEndpointOptions: {tlsSecurityPolicy: 'Policy-Min-TLS-1-2-PFS-2023-10'}});
  new es.Domain(this, 'ExplicitlyNonCompliant', {tlsSecurityPolicy: es.TLSSecurityPolicy.TLS_1_2_PFS});
  new oss.CfnDomain(this, 'Example', {domainEndpointOptions: {tlsSecurityPolicy: 'Policy-Min-TLS-1-2-PFS-2023-10'}});
  new oss.Domain(this, 'Example', {tlsSecurityPolicy: oss.TLSSecurityPolicy.TLS_1_2_PFS});


}
"#,
                vec![
                    ExpectedError::at("AWSApiGateway", 8, 21)
                        .with_description("Change this code to enforce TLS 1.2 or above."),
                    ExpectedError::at("AWSApiGateway", 13, 21)
                        .with_description("Change this code to enforce TLS 1.2 or above."),
                    ExpectedError::at("enforceTLS12", 19, 26)
                        .with_description("Change this code to enforce TLS 1.2 or above."),
                    ExpectedError::at("enforceTLS12", 25, 24)
                        .with_description("Change this code to enforce TLS 1.2 or above."),
                    ExpectedError::at("enforceTLS12", 31, 26)
                        .with_description("Change this code to enforce TLS 1.2 or above."),
                    ExpectedError::at("enforceTLS12", 37, 24)
                        .with_description("Change this code to enforce TLS 1.2 or above."),
                    ExpectedError::line("AWSApiGateway", 48)
                        .with_description("Change this code to enforce TLS 1.2 or above."),
                    ExpectedError::line("AWSOpenElasticSearch", 50).with_description(
                        r#"Omitting "tlsSecurityPolicy" enables a deprecated version of TLS. Set it to enforce TLS 1.2 or above."#,
                    ),
                    ExpectedError::line("AWSOpenElasticSearch", 51),
                    ExpectedError::line("AWSOpenElasticSearch", 52),
                    ExpectedError::line("AWSOpenElasticSearch", 53),
                    ExpectedError::line("AWSApiGateway", 55),
                    ExpectedError::line("AWSOpenElasticSearch", 57),
                    ExpectedError::line("AWSOpenElasticSearch", 58),
                    ExpectedError::line("AWSOpenElasticSearch", 59),
                    ExpectedError::line("AWSOpenElasticSearch", 60),
                    ExpectedError::line("AWSApiGateway", 62),
                    ExpectedError::line("AWSOpenElasticSearch", 64),
                    ExpectedError::line("AWSOpenElasticSearch", 65),
                    ExpectedError::line("AWSOpenElasticSearch", 66),
                    ExpectedError::line("AWSOpenElasticSearch", 67),
                    ExpectedError::line("AWSOpenElasticSearch", 68),
                    ExpectedError::line("AWSOpenElasticSearch", 69),
                    ExpectedError::line("AWSOpenElasticSearch", 70),
                    ExpectedError::line("AWSOpenElasticSearch", 71),
                    ExpectedError::line("AWSApiGateway", 73),
                    ExpectedError::line("AWSOpenElasticSearch", 75),
                    ExpectedError::line("AWSOpenElasticSearch", 76),
                    ExpectedError::line("AWSOpenElasticSearch", 77),
                    ExpectedError::line("AWSOpenElasticSearch", 78),
                ],
            ),
        ],
    );
}
