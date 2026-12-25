package demo

const Region = "eu-west-1"
const TitleI18nKey = "overwriteConfirm.modal.shareableLink.description"
const StorageKey = "editor.exportQuality.widthByFormat"
const PublicKeyPath = "fixtures/signing/custom-public-key.pem"
const ProxySubKey = "SOFTWARE\\Microsoft\\Windows\\CurrentVersion\\Internet Settings"
const TokenNames = "DEPLOY_REGISTRY_TOKEN,BILLING_WEBHOOK_TOKEN,FORGE_API_TOKEN,QUEUE_TOKEN"

type Login struct {
	SessionPublicKey string `protobuf:"bytes,3,opt,name=SessionPublicKey,proto3" json:"SessionPublicKey,omitempty"`
}
